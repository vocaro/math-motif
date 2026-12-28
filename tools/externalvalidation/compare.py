#!/usr/bin/env python3
"""Compare where Math Motif and a browser draw the parts of a fixed set of formulas.

Each element with an `id` in comparison/formulas.json is a part. Both sides draw the same markup
with the same OpenType MATH font, each part in its own color, and the tool compares the ink bounds
of each color. A difference above the tolerance needs a review in comparison/review.json.
See doc/developer-guide.md.
"""
import argparse
import base64
import copy
import hashlib
import html
import io
import json
import os
import plistlib
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
MATHML = 'http://www.w3.org/1998/Math/MathML'
FONT = Path('/System/Library/Fonts/Supplemental/STIXTwoMath.otf')
FALLBACK = 'Geeza Pro'   # what CoreText substitutes for the Arabic letters, which the math font lacks
SHAPE_TOLERANCE = 0.15   # share of a part's pixels with none of the other side's within half a point
SCALE = 4                # pixels per point in both pictures
TOLERANCE = 0.05         # em, for each edge of a part's ink bounds
PALETTE = ['#e00000', '#0000ff', '#00a000', '#ff00ff', '#00b0b0', '#ff9000', '#8000ff', '#808000']
BLACK, MARKER = '#000000', (0, 255, 0)
COLUMNS, ROWS, CELL_WIDTH, CELL_HEIGHT = 3, 3, 1600, 850  # Chrome paints only so tall a window
CELL_LEFT, CELL_TOP = 100, 80   # where a formula starts in its cell
APPLICATIONS = {'firefox': Path('/Applications/Firefox.app'), 'chrome': Path('/Applications/Google Chrome.app')}
EXECUTABLES = {'firefox': 'Contents/MacOS/firefox', 'chrome': 'Contents/MacOS/Google Chrome'}
CALIBRATION = {'id': 'calibration', 'kind': 'calibration', 'markup': '<mi id="x">x</mi><mo id="plus">+</mo><mi id="y">y</mi>'}

ET.register_namespace('', MATHML)


def document(case, markup):
    attributes = ''.join(f' {name}="{value}"' for name, value in
                         [('display', 'block' if case.get('display') else None), ('dir', case.get('dir'))] if value)
    return ET.fromstring(f'<math xmlns="{MATHML}"{attributes}>{markup}</math>')


def parts(root):
    """The ids of a document in order, each with the ids of its marked descendants."""
    found = {}
    for element in root.iter():
        name = element.get('id')
        if name is None:
            continue
        if name in found:
            raise ValueError(f'Duplicate part: {name}')
        found[name] = [e.get('id') for e in element.iter() if e is not element and e.get('id') is not None]
    return found


def colored(root, colors):
    root = copy.deepcopy(root)
    for element in root.iter():
        if element.get('id') in colors:
            element.set('mathcolor', colors[element.get('id')])
    return root


def displaced(root, name, offset='0.3em'):
    """Raises one part, so that a run can show that a misplaced part is reported."""
    root = copy.deepcopy(root)
    for parent in root.iter():
        for index, child in enumerate(parent):
            if child.get('id') == name:
                wrapper = ET.Element(f'{{{MATHML}}}mpadded', {'voffset': offset})
                wrapper.tail, child.tail = child.tail, None
                wrapper.append(child)
                parent[index] = wrapper
                return root
    raise ValueError(f'No part named {name}')


def prepare(cases, displacements):
    prepared = []
    for case in cases:
        native = document(case, case['markup'])
        reference = document(case, case.get('referenceMarkup', case['markup']))
        marks = parts(native)
        if set(marks) != set(parts(reference)):
            raise ValueError(f'{case["id"]}: the two markups name different parts')
        if len(marks) > len(PALETTE):
            raise ValueError(f'{case["id"]}: more than {len(PALETTE)} parts')
        colors = dict(zip(marks, PALETTE))
        native = colored(native, colors)
        for name in displacements.get(case['id'], []):
            native = displaced(native, name)
        prepared.append({**case, 'marks': marks, 'colors': colors,
                         'native': ET.tostring(native, encoding='unicode'),
                         'reference': ET.tostring(colored(reference, colors), encoding='unicode')})
    unknown = set(displacements) - {c['id'] for c in cases}
    if unknown:
        raise ValueError(f'Unknown formula: {", ".join(sorted(unknown))}')
    return prepared


# Drawing

def draw_native(cases, size, output, executable):
    directory = output / 'mathmotif'
    manifest = output / 'manifest.json'
    manifest.write_text(json.dumps({'cases': [{'id': c['id'], 'markup': c['native'], 'fontSize': size}
                                              for c in cases]}, indent=1, ensure_ascii=False))
    command = [executable] if executable else ['swift', 'run', '--jobs', '2', '--package-path', str(HERE / 'renderer'),
                                               'MathMLExternalRender']
    subprocess.run([*command, str(manifest), str(directory)], check=True)
    report = json.loads((directory / 'mathmotif.json').read_text())
    pictures = {}
    for result in report['cases']:
        if 'error' in result:
            pictures[result['id']] = {'error': result['error']}
            continue
        picture = Image.open(directory / result['image']).convert('RGBA')
        white = Image.new('RGBA', picture.size, 'white')
        white.alpha_composite(picture)
        pictures[result['id']] = {'image': white.convert('RGB'), 'baseline': round(result['imageOrigin']['y'])}
    return pictures, {'os': report['os']}


def page(cases, size):
    font = base64.b64encode(FONT.read_bytes()).decode()
    cells = []
    for index, case in enumerate(cases):
        root = ET.fromstring(case['reference'])
        # Display math is hosted inline, which keeps its baseline and its math style.
        if root.get('display') == 'block':
            del root.attrib['display']
            root.set('style', 'display:inline math;math-style:normal')
        left, top = index % COLUMNS * CELL_WIDTH, index // COLUMNS * CELL_HEIGHT
        # CSS zoom, not a larger font, so that the pixel lengths of the user-agent style sheet scale too.
        cells.append(f'<div style="left:{left + CELL_LEFT}px;top:{top + CELL_TOP}px"><div>{ET.tostring(root, encoding="unicode")}'
                     f'<span></span></div></div>')
    return ('<!doctype html><meta charset="utf-8"><style>'
            f'@font-face{{font-family:Compared;src:url(data:font/otf;base64,{font})}}'
            'html,body{margin:0;background:#fff;color:#000}'
            'body>div{position:absolute;white-space:nowrap}'
            f'div>div{{zoom:{SCALE};font:{size}px Compared,"{FALLBACK}";line-height:normal}}'
            f'math{{font-family:Compared,"{FALLBACK}"}}'
            'span{display:inline-block;width:2px;height:2px;margin-left:20px;background:#0f0}</style>'
            + ''.join(cells))


def version(renderer):
    with (APPLICATIONS[renderer] / 'Contents/Info.plist').open('rb') as file:
        return plistlib.load(file)['CFBundleShortVersionString']


def screenshot(renderer, source, target, width, height, timeout=300):
    """Runs a headless browser of its own, with a new profile, and stops only that process."""
    profile = tempfile.mkdtemp(prefix=f'compare-{renderer}-')
    executable = str(APPLICATIONS[renderer] / EXECUTABLES[renderer])
    if renderer == 'firefox':
        arguments = ['--headless', '--no-remote', '--profile', profile, f'--window-size={width},{height}',
                     '--screenshot', str(target), source.as_uri()]
    else:
        arguments = ['--headless=new', '--no-first-run', '--no-default-browser-check', '--use-mock-keychain',
                     '--password-store=basic', '--hide-scrollbars', '--force-device-scale-factor=1',
                     '--force-color-profile=srgb', f'--user-data-dir={profile}', f'--window-size={width},{height}',
                     f'--screenshot={target}', source.as_uri()]
    target.unlink(missing_ok=True)
    log = tempfile.TemporaryFile()
    process = subprocess.Popen([executable, *arguments], stdout=log, stderr=log, start_new_session=True)
    try:
        process.wait(timeout=timeout)  # A hang bound, not a time limit.
    finally:
        if process.poll() is None:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()
        shutil.rmtree(profile, ignore_errors=True)
    if not target.exists():
        log.seek(0)
        raise RuntimeError(f'{renderer} made no screenshot:\n{log.read().decode(errors="replace")[-2000:]}')


def draw_reference(renderer, cases, size, output, capture=screenshot, build=page):
    """Draws the formulas on pages that `build` makes, each formula with the marker of its baseline."""
    pictures = {}
    for start in range(0, len(cases), COLUMNS * ROWS):
        batch = cases[start:start + COLUMNS * ROWS]
        stem = f'{renderer}-{start // (COLUMNS * ROWS)}'
        source, target = output / f'{stem}.html', output / f'{stem}.png'
        source.write_text(build(batch, size))
        width, height = COLUMNS * CELL_WIDTH, ROWS * CELL_HEIGHT
        capture(renderer, source.resolve(), target.resolve(), width, height)
        whole = Image.open(target).convert('RGB')
        if whole.size != (width, height):
            raise RuntimeError(f'{renderer} drew {whole.size} pixels, not {(width, height)}')
        for index, case in enumerate(batch):
            pictures[case['id']] = cell_picture(whole, index)
    return pictures


def cell_picture(whole, index):
    left, top = index % COLUMNS * CELL_WIDTH, index // COLUMNS * CELL_HEIGHT
    cell = whole.crop((left, top, left + CELL_WIDTH, top + CELL_HEIGHT))
    red, green, blue = cell.split()
    marker = ImageChops.multiply(ImageChops.multiply(red.point(lambda v: 255 if v == 0 else 0),
                                                     green.point(lambda v: 255 if v == 255 else 0)),
                                 blue.point(lambda v: 255 if v == 0 else 0)).getbbox()
    if marker is None:
        return {'error': 'the formula does not fit its cell'}
    ImageDraw.Draw(cell).rectangle((marker[0] - 2, marker[1] - 2, marker[2] + 1, marker[3] + 1), fill='white')
    ink = ImageChops.invert(cell).point(lambda v: 255 if v >= 40 else 0).getbbox()
    if ink and (ink[0] == 0 or ink[1] == 0 or ink[2] == CELL_WIDTH or ink[3] == CELL_HEIGHT):
        return {'error': 'the formula reaches the edge of its cell'}
    return {'image': cell, 'baseline': marker[3]}


# Measuring

def classify(pixel, colors):
    """The color whose blend with white the pixel is, or None for white and mixtures of colors."""
    value = [255 - v for v in pixel]
    if max(value) < 40:
        return None
    best = None
    for color in colors:
        full = [255 - int(color[i:i + 2], 16) for i in (1, 3, 5)]
        coverage = sum(a * b for a, b in zip(value, full)) / sum(b * b for b in full)
        if not 0.4 <= coverage <= 1.15:
            continue
        residual = sum((a - coverage * b) ** 2 for a, b in zip(value, full)) ** 0.5
        if residual < 40 and (best is None or residual < best[0]):
            best = (residual, color)
    return best and best[1]


def union(boxes):
    boxes = [b for b in boxes if b]
    if not boxes:
        return None
    return (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))


def measure(picture, case, size):
    """Ink bounds by part in em: x from the formula's leftmost ink, y from the baseline, y down."""
    image = picture['image']
    area = ImageChops.invert(image).point(lambda v: 255 if v >= 40 else 0).getbbox()
    if area is None:
        return {}
    colors = [BLACK, *case['colors'].values()]
    cache, found = {}, {}
    pixels = image.crop(area).load()
    points = {}
    for y in range(area[3] - area[1]):
        for x in range(area[2] - area[0]):
            pixel = pixels[x, y]
            if pixel not in cache:
                cache[pixel] = classify(pixel, colors)
            color = cache[pixel]
            if color is None:
                continue
            points.setdefault(color, []).append((x, y))
            box = found.get(color)
            if box is None:
                found[color] = [x, y, x + 1, y + 1]
            else:
                box[0], box[1] = min(box[0], x), min(box[1], y)
                box[2], box[3] = max(box[2], x + 1), max(box[3], y + 1)
    whole = union(found.values())
    masks = {}
    for name, color in case['colors'].items():
        if color in found:
            left, top, right, bottom = found[color]
            masks[name] = Image.new('L', (right - left, bottom - top))
            for x, y in points[color]:
                masks[name].putpixel((x - left, y - top), 255)
    own = {name: found.get(color) for name, color in case['colors'].items()}
    boxes = {'(all)': whole, '(unmarked)': found.get(BLACK)}
    for name, descendants in case['marks'].items():
        boxes[name] = union([own[name], *(own[d] for d in descendants)])
        if descendants:
            boxes[f'{name}:own'] = own[name]
    unit = size * SCALE
    origin_x, baseline = whole[0], picture['baseline'] - area[1]
    return {name: {'left': round((b[0] - origin_x) / unit, 3), 'right': round((b[2] - origin_x) / unit, 3),
                   'top': round((b[1] - baseline) / unit, 3), 'bottom': round((b[3] - baseline) / unit, 3)}
            for name, b in boxes.items() if b}, masks


def mismatch(first, second):
    """The share of the pixels of two drawings of a part, each at its own corner, that are not
    near a pixel of the other: a mirrored or substituted glyph can have the same bounds."""
    size = (max(first.width, second.width) + 4, max(first.height, second.height) + 4)
    masks = []
    for mask in (first, second):
        canvas = Image.new('L', size)
        canvas.paste(mask, (2, 2))
        masks.append(canvas)
    count = lambda image: image.histogram()[255]
    alone = sum(count(ImageChops.subtract(a, b.filter(ImageFilter.MaxFilter(5))))
                for a, b in (masks, masks[::-1]))
    return alone / max(1, count(ImageChops.lighter(*masks)))


def shapes(native, reference, masks, others, found):
    """Parts of the same size whose pixels differ."""
    for name in masks:
        if name not in others:
            continue
        size = lambda box: (box['right'] - box['left'], box['bottom'] - box['top'])
        own = f'{name}:own' if f'{name}:own' in native else name
        if own not in reference or any(abs(a - b) > TOLERANCE for a, b in zip(size(native[own]), size(reference[own]))):
            continue
        if mismatch(masks[name], others[name]) > SHAPE_TOLERANCE:
            found[f'{name}:shape'] = 'drawn with another shape'


EDGES = ('left', 'right', 'top', 'bottom')


def differences(native, reference):
    """Parts whose edges differ by more than the tolerance, Math Motif minus the reference."""
    found = {}
    for name in [*reference, *(n for n in native if n not in reference)]:
        if name not in native:
            found[name] = 'not drawn by Math Motif'
        elif name not in reference:
            found[name] = 'not drawn by the reference'
        else:
            delta = [round(native[name][e] - reference[name][e], 3) for e in EDGES]
            if max(map(abs, delta)) > TOLERANCE:
                found[name] = delta
    return found


def review_status(observed, review):
    if review is None:
        return 'unreviewed'
    recorded = review['observed']
    same = observed == recorded if isinstance(observed, str) or isinstance(recorded, str) else \
        all(abs(a - b) <= TOLERANCE for a, b in zip(observed, recorded))
    if not same:
        return 'changed since review'
    if review['verdict'] not in ('acceptable', 'fault') or not review.get('reason'):
        return 'unreviewed'
    return review['verdict']


# Reporting

def font_record():
    data = FONT.read_bytes()
    record = {'path': str(FONT), 'sha256': hashlib.sha256(data).hexdigest()}
    tables = struct.unpack_from('>H', data, 4)[0]
    for index in range(tables):
        tag, _, offset, _ = struct.unpack_from('>4sIII', data, 12 + 16 * index)
        if tag == b'name':
            _, count, strings = struct.unpack_from('>HHH', data, offset)
            for entry in range(count):
                platform, _, _, identifier, length, start = struct.unpack_from('>6H', data, offset + 6 + 12 * entry)
                if identifier == 5 and platform == 3:
                    begin = offset + strings + start
                    record['version'] = data[begin:begin + length].decode('utf-16-be')
    return record


def aligned(pictures, size):
    """The pictures on canvases that share a baseline and a leftmost ink column."""
    boxes = []
    for picture in pictures:
        image, baseline = picture['image'], picture['baseline']
        left, top, right, bottom = ImageChops.invert(image).point(lambda v: 255 if v >= 40 else 0).getbbox() \
            or (0, baseline - 1, 1, baseline)
        boxes.append((left, top, right, bottom, baseline))
    above = max(b - t for _, t, _, _, b in boxes) + 16
    below = max(bottom - b for _, _, _, bottom, b in boxes) + 16
    width = max(r - l for l, _, r, _, _ in boxes) + 32
    canvases = []
    for picture, (left, _, _, _, baseline) in zip(pictures, boxes):
        canvas = Image.new('RGB', (width, above + below), 'white')
        canvas.paste(picture['image'], (16 - left, above - baseline))
        canvases.append(canvas)
    return canvases, above


def composite(names, pictures, size):
    """One picture of a formula: each renderer's drawing, then an overlay of the first two."""
    canvases, baseline = aligned(pictures, size)
    if len(canvases) > 1:
        ink = [c.convert('L').point(lambda v: 255 if v < 160 else 0) for c in canvases[:2]]
        overlay = Image.new('RGB', canvases[0].size, 'white')
        overlay.paste((230, 0, 0), mask=ink[0])
        overlay.paste((0, 90, 255), mask=ink[1])
        overlay.paste((0, 0, 0), mask=ImageChops.multiply(*ink))
        canvases.append(overlay)
        names = [*names, 'overlay (red: Math Motif only, blue: reference only)']
    width, height = canvases[0].size
    width = max(width, 420)
    result = Image.new('RGB', (width * len(canvases), height + 24), 'white')
    draw = ImageDraw.Draw(result)
    for index, (name, canvas) in enumerate(zip(names, canvases)):
        result.paste(canvas, (index * width, 24))
        draw.text((index * width + 6, 6), name, fill='black')
        draw.line((index * width, 0, index * width, height + 24), fill=(150, 150, 150))
    draw.line((0, 24 + baseline, result.width, 24 + baseline), fill=(200, 200, 200))
    return result


def gallery(report, output):
    articles = []
    for case in report['cases']:
        rows = ''.join(
            f'<tr><td>{html.escape(d["part"])}</td><td>{html.escape(str(d["observed"]))}</td>'
            f'<td>{html.escape(d["status"])}</td><td>{html.escape(d.get("reason", ""))}</td></tr>'
            for d in case.get('differences', []))
        picture = f'<img src="{case["picture"]}" alt="">' if case.get('picture') else ''
        note = ' '.join(case[k] for k in ('unjudged', 'note', 'referenceNote', 'error') if k in case)
        articles.append(f'<h2>{html.escape(case["id"])}</h2><p>{html.escape(note)}</p>{picture}'
                        + (f'<table><tr><th>Part</th><th>Left, right, top, bottom (em)</th><th>Review</th>'
                           f'<th>Reason</th></tr>{rows}</table>' if rows else '')
                        + f'<details><summary>Markup</summary><pre>{html.escape(case["markup"])}</pre></details>')
    head = {k: v for k, v in report.items() if k != 'cases'}
    (output / 'index.html').write_text(
        '<!doctype html><meta charset="utf-8"><title>Renderer comparison</title><style>body{font:14px system-ui;'
        'margin:24px}img{max-width:100%}td,th{border:1px solid #bbb;padding:3px 8px;text-align:left}'
        'table{border-collapse:collapse}pre{white-space:pre-wrap}</style><h1>Renderer comparison</h1>'
        f'<pre>{html.escape(json.dumps(head, indent=2))}</pre>' + ''.join(articles))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('output', type=Path, help='directory for the report, the gallery and the pictures')
    parser.add_argument('--renderer', choices=sorted(APPLICATIONS), default='firefox',
                        help='the reference whose differences need a review')
    parser.add_argument('--also', choices=sorted(APPLICATIONS), help='a second reference, shown but not reviewed')
    parser.add_argument('--formulas', type=Path, default=HERE / 'comparison/formulas.json')
    parser.add_argument('--reviews', type=Path, default=HERE / 'comparison/review.json')
    parser.add_argument('--displace', action='append', default=[], metavar='FORMULA/PART',
                        help="raise one part in Math Motif's drawing, to show that the run reports it")
    parser.add_argument('--native', help='a built MathMLExternalRender to run in place of `swift run`')
    args = parser.parse_args(argv)

    source = json.loads(args.formulas.read_text())
    size = source['fontSize']
    displacements = {}
    for item in args.displace:
        formula, _, part = item.partition('/')
        displacements.setdefault(formula, []).append(part)
    cases = prepare([CALIBRATION, *source['cases']], displacements)
    reviews = json.loads(args.reviews.read_text()) if args.reviews.exists() else {}
    reviewed = reviews.get(args.renderer, {})
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / 'pictures').mkdir(exist_ok=True)

    native, platform = draw_native(cases, size, args.output, args.native)
    renderers = [args.renderer] + ([args.also] if args.also and args.also != args.renderer else [])
    references = {name: draw_reference(name, cases, size, args.output) for name in renderers}
    report = {'mathMotif': {'revision': subprocess.run(['git', '-C', str(ROOT), 'describe', '--always', '--dirty'],
                                                       capture_output=True, text=True).stdout.strip(), **platform},
              'renderers': {name: version(name) for name in renderers}, 'reviewedRenderer': args.renderer,
              'reviewedVersion': reviewed.get('version'), 'font': font_record(), 'fallbackFont': FALLBACK,
              'fontSize': size,
              'tolerance': TOLERANCE, 'units': 'em; ink bounds, Math Motif minus the reference', 'cases': []}
    counts, unused = Counter(), set(reviewed.get('differences', {}))
    for case in cases:
        record = {'id': case['id'], 'kind': case['kind'], 'markup': case['native']}
        for key in ('referenceNote', 'unjudged'):
            if key in case:
                record[key] = case[key]
        if case['id'] in reviews.get('unjudged', {}):
            record['note'] = reviews['unjudged'][case['id']]
        report['cases'].append(record)
        drawn = {'Math Motif': native[case['id']], **{n: references[n][case['id']] for n in renderers}}
        errors = [f'{name}: {picture["error"]}' for name, picture in drawn.items() if 'error' in picture]
        if errors:
            record['error'] = '; '.join(errors)
            counts['errors'] += 1
            continue
        record['picture'] = f'pictures/{case["id"]}.png'
        composite([f'{n} {report["renderers"].get(n, "")}' for n in drawn], list(drawn.values()), size) \
            .save(args.output / record['picture'])
        measurements = {name: measure(picture, case, size) for name, picture in drawn.items()}
        measured = {name: boxes for name, (boxes, _) in measurements.items()}
        record['parts'] = measured
        if args.also and args.also != args.renderer:
            record[f'{args.also}Differences'] = differences(measured['Math Motif'], measured[args.also])
        found = differences(measured['Math Motif'], measured[args.renderer])
        shapes(measured['Math Motif'], measured[args.renderer], measurements['Math Motif'][1],
               measurements[args.renderer][1], found)
        if case['id'] == 'calibration':
            if found:
                raise SystemExit(f'A plain row differs, so the two sides do not share font and scale: {found}')
            continue
        if 'unjudged' in case:
            counts['unjudged formulas'] += 1
            continue
        counts['judged formulas'] += 1
        record['differences'] = []
        for part, observed in found.items():
            key = f'{case["id"]}/{part}'
            review = reviewed.get('differences', {}).get(key)
            status = review_status(observed, review)
            unused.discard(key)
            counts[status] += 1
            entry = {'part': part, 'observed': observed, 'status': status}
            if review:
                entry['reason'] = review['reason']
            record['differences'].append(entry)
    report['staleReviews'] = sorted(unused)
    report['counts'] = dict(counts)
    (args.output / 'report.json').write_text(json.dumps(report, indent=1, ensure_ascii=False) + '\n')
    gallery(report, args.output)

    for name, installed in report['renderers'].items():
        print(f'{name} {installed}')
    if report['reviewedVersion'] not in (None, report['renderers'][args.renderer]):
        print(f'The reviews were recorded with {args.renderer} {report["reviewedVersion"]}.')
    if reviewed.get('fontSHA256') not in (None, report['font']['sha256']):
        print('The reviews were recorded with another build of the font.')
    for record in report['cases']:
        if 'error' in record:
            print(f'ERROR {record["id"]}: {record["error"]}')
        for d in record.get('differences', []):
            if d['status'] not in ('acceptable', 'fault'):
                print(f'{d["status"].upper()} {record["id"]}/{d["part"]}: {d["observed"]}')
    for key in report['staleReviews']:
        print(f'STALE REVIEW {key}: no difference above the tolerance')
    print(json.dumps(report['counts']))
    print(f'Gallery: {args.output / "index.html"}')
    failed = counts['errors'] or counts['unreviewed'] or counts['changed since review'] or report['staleReviews']
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
