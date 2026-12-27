#!/usr/bin/env python3
"""Draw selected formulas with Math Motif and other renderers side by side in one picture.

Without `--all` it draws the README's pairs, each a formula by another renderer and by Math Motif, and
replaces the README's picture. With `--all` it draws every formula with every renderer, for review by
eye, and leaves the README alone. See doc/developer-guide.md.
"""
import argparse
import base64
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

import browser_page
import compare
import peers
from contact_sheet_formulas import FORMULAS, PAIRS

ROOT = compare.ROOT
SIZE = 20                      # points; compare.SCALE pixels to the point
README_SHEET = ROOT / 'doc/renderings/contact-sheet.png'
# TeX sets the formulas at 10 of its points, for which LaTeX's spacing and unicode-math's choice of script
# glyphs are designed, and the pages are rasterized larger. The rest are the points of one page.
TEX_SIZE, TEX_WIDTH, TEX_HEIGHT, TEX_LEFT, TEX_BASELINE = 10, 150, 100, 5, 45
TEX_SCALE = SIZE * compare.SCALE // TEX_SIZE   # pixels to one of TeX's points, of which an inch has 72.27
PAD, GAP, TITLE = 28, 16, 44   # pixels
ROWS = 15                      # formulas in one picture; many viewers refuse a side of more than 8000 pixels
LABEL_FONT = '/System/Library/Fonts/Helvetica.ttc'
SAFARI = Path('/Applications/Safari.app')
RENDERERS = ['Math Motif', 'LuaTeX', 'XeTeX', 'MathJax', 'KaTeX', 'SwiftMath', 'Safari', 'Firefox', 'Chrome']
TEX = {'LuaTeX': 'lualatex', 'XeTeX': 'xelatex'}
# Libraries that make HTML or SVG, with the packages of peer-pins.json that each needs. Firefox runs them and
# draws what they make: MathJax's mml3 extension needs a browser with XSLT, which Chrome does not have.
WEB = {'MathJax': ['mathjax', '@mathjax/mathjax-stix2-font'], 'KaTeX': ['katex']}
WEB_BROWSER = 'firefox'
MATHJAX = {
    # The TeX component loads the extension for \\cancel when a formula needs it.
    'loader': {'load': ['input/tex', 'input/mml', '[mml]/mml3', 'output/svg'], 'paths': {'mathjax': '/mathjax'}},
    'tex': {'packages': {'[-]': ['noundefined', 'noerrors']}},
    'output': {'font': 'mathjax-stix2', 'fontPath': '/%%FONT%%-font'},
    'svg': {'fontCache': 'none'}, 'startup': {'typeset': False}}
SWIFTMATH = peers.SWIFTMATH
# The fonts of the columns that cannot have the system's STIX Two Math, with the reason for the caption.
OTHER_FONTS = {
    'MathJax': ('MathJax STIX2', "MathJax's own build of STIX Two"),
    'KaTeX': ('KaTeX fonts', 'the only ones its layout has measurements for'),
    # Its converter rejects STIX Two Math, and with its XITS Math it draws a missing-glyph box for \\overrightarrow.
    'SwiftMath': ('Latin Modern Math', "its default font, since it cannot use STIX Two Math")}
# What a renderer says of a command that it does not have.
UNKNOWN_COMMAND = re.compile(r'Undefined control sequence|Invalid command')
# Elements and attributes of the formulas that a browser does not implement.
ELEMENTARY = ('mstack', 'mlongdiv')
UNSUPPORTED = {'Safari': (*ELEMENTARY, 'bevelled'), 'Firefox': (*ELEMENTARY, 'bevelled'),
               'Chrome': (*ELEMENTARY, 'bevelled', 'menclose')}


class RendererError(Exception):
    pass


def missing(renderer):
    """Why a renderer cannot run on this Mac, or None."""
    if renderer in TEX:
        absent = [tool for tool in (TEX[renderer], 'pdftoppm') if shutil.which(tool) is None]
        return f'{" and ".join(absent)} not found' if absent else None
    if renderer in WEB:
        return missing('Firefox') or peers.missing(WEB[renderer])
    if renderer == 'SwiftMath':
        if shutil.which('swift') is None:
            return 'swift not found'
        return None if swiftmath_revision() else 'SwiftMath not fetched; run peers.py'
    if renderer == 'Safari':
        return None if shutil.which('swiftc') else 'swiftc not found'
    if renderer in ('Firefox', 'Chrome'):
        path = compare.APPLICATIONS[renderer.lower()]
        return None if path.exists() else f'{path} not found'
    return None


def unsupported(renderer, case):
    """What of a formula a renderer does not support, or None."""
    if renderer in TEX:
        return case['noTeX']
    if renderer in ('KaTeX', 'SwiftMath') and case['noTeX']:
        return case['noLaTeX']
    for name in UNSUPPORTED.get(renderer, ()):
        if re.search(rf'<{name}\b|\s{name}=', case['markup']):
            return f'no {name}'
    return None


def experimental(case):
    """Whether MathJax needs its mml3 extension for a formula."""
    return case['dir'] == 'rtl' or any(f'<{name}' in case['markup'] for name in ELEMENTARY)


# Drawing

def tex_source(cases):
    """One page for each formula, with its baseline at a known height."""
    pages = []
    for case in cases:
        style = r'\displaystyle' if case['display'] else r'\textstyle'
        pages.append(rf'\sheetpage{{{style} {case["tex"]}}}')
    font = compare.FONT
    # The script sizes are the font's own percentages, 70 and 55.
    return '\n'.join([
        r'\documentclass{article}',
        rf'\usepackage[paperwidth={TEX_WIDTH}pt,paperheight={TEX_HEIGHT}pt,margin=0pt]{{geometry}}',
        r'\usepackage{amsmath,cancel,unicode-math}',
        rf'\setmainfont{{{font.name}}}[Path={font.parent}/]',
        rf'\setmathfont{{{font.name}}}[Path={font.parent}/]',
        rf'\DeclareMathSizes{{{TEX_SIZE}}}{{{TEX_SIZE}}}{{{TEX_SIZE * .7:g}}}{{{TEX_SIZE * .55:g}}}',
        r'\pagestyle{empty}\parindent=0pt \topskip=0pt \tracinglostchars=3',
        rf'\newcommand\sheetpage[1]{{\hbox{{\vrule width0pt height{TEX_BASELINE}pt \kern{TEX_LEFT}pt\smash{{$#1$}}}}\newpage}}',
        r'\begin{document}', *pages, r'\end{document}', ''])


def draw_tex(renderer, cases, output):
    directory = output / TEX[renderer]
    shutil.rmtree(directory, ignore_errors=True)
    directory.mkdir(parents=True)
    (directory / 'sheet.tex').write_text(tex_source(cases))
    run = subprocess.run([TEX[renderer], '-interaction=nonstopmode', '-halt-on-error', '-no-shell-escape', 'sheet.tex'],
                         cwd=directory, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors='replace', timeout=300)
    if run.returncode:
        raise RendererError(f'{renderer} failed:\n{run.stdout[-2000:]}')
    subprocess.run(['pdftoppm', '-png', '-r', f'{72.27 * TEX_SCALE:g}', 'sheet.pdf', 'page'], cwd=directory, check=True, timeout=300)
    pages = sorted(directory.glob('page-*.png'))
    if len(pages) != len(cases):
        raise RendererError(f'{renderer} made {len(pages)} pages for {len(cases)} formulas')
    return {case['id']: {'image': Image.open(page).convert('RGB'), 'baseline': TEX_BASELINE * TEX_SCALE}
            for case, page in zip(cases, pages)}


def draw_webkit(cases, output):
    executable, versions = output / 'webkit_snapshot', []
    subprocess.run(['swiftc', '-swift-version', '6', str(compare.HERE / 'webkit_snapshot.swift'), '-o', str(executable)],
                   check=True, timeout=600)

    def capture(_, source, target, width, height):
        run = subprocess.run([str(executable), str(source), str(target), str(width), str(height)],
                             stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=300)
        if run.returncode:
            raise RendererError(f'Safari failed: {run.stderr[-2000:]}')
        versions.append(run.stdout.strip())
    return compare.draw_reference('webkit', cases, SIZE, output, capture), versions[-1]


def web_page(engine):
    """A page of what a library made, in the layout of compare.page, with the library's own style sheet."""
    if engine == 'KaTeX':
        dist = peers.folder('katex') / 'dist'
        embed = lambda match: f'url(data:font/woff2;base64,{base64.b64encode((dist / match[1]).read_bytes()).decode()})'
        # KaTeX enlarges its text to 1.21 em, to go with a text face; the other columns do not.
        style = re.sub(r'url\((fonts/[^)]*\.woff2)\)', embed, (dist / 'katex.min.css').read_text()) + '.katex{font-size:1em}'
    else:
        style = 'mjx-container>svg{overflow:visible}'

    def build(cases, size):
        cells = []
        for index, case in enumerate(cases):
            left, top = index % compare.COLUMNS * compare.CELL_WIDTH, index // compare.COLUMNS * compare.CELL_HEIGHT
            cells.append(f'<div class="cell" style="left:{left + compare.CELL_LEFT}px;top:{top + compare.CELL_TOP}px"><div>{case["html"]}'
                         '<span class="marker"></span></div></div>')
        return (f'<!doctype html><meta charset="utf-8"><style>{style}'
                'html,body{margin:0;background:#fff;color:#000}.cell{position:absolute;white-space:nowrap}'
                f'.cell>div{{zoom:{compare.SCALE};font-size:{size}px}}'
                '.marker{display:inline-block;width:2px;height:2px;margin-left:20px;background:#0f0}</style>' + ''.join(cells))
    return build


def draw_web(renderer, cases, output):
    """The library makes its markup in a page of Firefox, which then draws a page of all of it."""
    if not cases:
        return {}
    engine = renderer.lower()
    # KaTeX reads only LaTeX. MathJax gets it too, its authors' usual input, and MathML where there is no LaTeX.
    formulas = [{'id': c['id'], 'display': c['display'], 'tex': c['tex'], 'markup': c['native']} for c in cases]
    folders = {'tools': compare.HERE} | {name.rpartition('/')[2]: peers.folder(name) for name in WEB[renderer]}
    load = '<script src="/tools/peer_markup.js"></script>'
    if renderer == 'KaTeX':
        head, ready = '<script src="/katex/dist/katex.js"></script>', 'Promise.resolve()'
    else:
        head, ready = f'<script>MathJax={json.dumps(MATHJAX)}</script><script src="/mathjax/startup.js"></script>', 'MathJax.startup.promise'
    body = f'<script>{ready}.then(() => markup("{renderer}", {embedded(formulas)}, {SIZE})).then(report, fail)</script>'
    made = browser_page.run(WEB_BROWSER, head + load, body, folders)
    pictures = {name: failure(result['error']) for name, result in made.items() if 'error' in result}
    drawable = [{**c, 'html': made[c['id']]['html']} for c in cases if 'html' in made[c['id']]]
    capture = lambda _, *arguments: compare.screenshot(WEB_BROWSER, *arguments)
    return pictures | compare.draw_reference(engine, drawable, SIZE, output, capture, web_page(renderer))


def embedded(value):
    """JSON for a script inside a page."""
    return json.dumps(value).replace('<', '\\u003c')


def failure(message):
    """A command that the renderer does not have is a formula it does not support. Anything else is an error."""
    return {'unsupported' if UNKNOWN_COMMAND.search(message) else 'error': message}


def swiftmath_revision():
    """The commit of SwiftMath that SwiftPM has fetched, or None."""
    checkout = SWIFTMATH / '.build/checkouts/SwiftMath'
    if not checkout.is_dir():
        return None
    return subprocess.run(['git', '-C', str(checkout), 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()


def draw_swiftmath(cases, output):
    directory, manifest = output / 'swiftmath', output / 'swiftmath.json'
    manifest.write_text(json.dumps([{'id': c['id'], 'tex': c['tex'], 'display': c['display']} for c in cases]))
    subprocess.run(['swift', 'run', '--jobs', '2', '-c', 'release', '--package-path', str(SWIFTMATH), 'Draw', str(manifest),
                    str(directory), 'latinmodern-math', str(SIZE), str(compare.SCALE)], check=True, timeout=1800)
    return {d['id']: failure(d['error']) if 'error' in d else
            {'image': Image.open(directory / f'{d["id"]}.png').convert('RGB'), 'baseline': round(d['baseline'])}
            for d in json.loads((directory / 'drawings.json').read_text())}


def revision(description):
    """The release that `git describe --long` names, with the commit unless it is the release's own."""
    release, distance, commit = description.rsplit('-', 2)
    release = release.removeprefix('v')
    return release if distance == '0' else f'{release} + {distance} commits ({commit[1:]})'


def draw(renderer, cases, output, native):
    """The pictures by formula, each with its baseline or an error, and the renderer's versions."""
    if renderer == 'Math Motif':
        pictures, platform = compare.draw_native(cases, SIZE, output, native)
        git = lambda *arguments: subprocess.run(['git', '-C', str(ROOT), *arguments], check=True, capture_output=True,
                                                text=True).stdout.strip()
        return pictures, {'version': revision(git('describe', '--tags', '--long', '--match', 'v[0-9]*', 'HEAD')), **platform,
                          'sourceTree': git('rev-parse', 'HEAD:src'), 'sourceModified': bool(git('status', '--porcelain', 'src'))}
    if renderer in TEX:
        line = lambda command, stream: getattr(subprocess.run(command, capture_output=True, text=True), stream).splitlines()[0]
        banner = line([TEX[renderer], '--version'], 'stdout')
        return draw_tex(renderer, cases, output), {
            'version': re.search(r'Version (\S+)' if renderer == 'LuaTeX' else r'-(0\.\d+)', banner)[1],
            'banner': banner, 'rasterizer': line(['pdftoppm', '-v'], 'stderr')}
    if renderer in WEB:
        return draw_web(renderer, cases, output), {
            'version': peers.PINS[WEB[renderer][0]]['version'], 'packages': {name: peers.PINS[name] for name in WEB[renderer]},
            'drawnBy': f'Firefox {compare.version(WEB_BROWSER)}'}
    if renderer == 'SwiftMath':
        commit = swiftmath_revision()
        return draw_swiftmath(cases, output), {'version': commit[:7], 'commit': commit}
    if renderer == 'Safari':
        pictures, engine = draw_webkit(cases, output)
        compare.APPLICATIONS.setdefault('safari', SAFARI)
        return pictures, {'version': compare.version('safari') if SAFARI.exists() else 'not installed', 'webKit': engine}
    name = renderer.lower()
    return compare.draw_reference(name, cases, SIZE, output), {'version': compare.version(name)}


# The sheet

def ink(image):
    return ImageChops.invert(image).convert('L').point(lambda v: 255 if v else 0).getbbox()


def sheet(cases, renderers, drawn, versions, footer):
    """A row for each formula, with the drawings on one baseline. The pixels are the renderers' own."""
    label, small = ImageFont.truetype(LABEL_FONT, 30), ImageFont.truetype(LABEL_FONT, 22)
    boxes = {}
    for case in cases:
        for renderer in renderers:
            picture = drawn[renderer].get(case['id'], {})
            if 'image' in picture:
                boxes[case['id'], renderer] = ink(picture['image'])
                if boxes[case['id'], renderer] is None:
                    raise RendererError(f'{renderer} drew nothing for {case["id"]}')
    columns = [max([230, *(box[2] - box[0] for (_, r), box in boxes.items() if r == renderer)]) + 2 * PAD for renderer in renderers]
    lefts = [sum(columns[:index]) + PAD for index in range(len(columns))]
    heights = []
    for case in cases:
        extents = [(drawn[r][case['id']]['baseline'], boxes[case['id'], r]) for r in renderers if (case['id'], r) in boxes]
        heights.append((max(baseline - box[1] for baseline, box in extents), max(box[3] - baseline for baseline, box in extents)))
    width, head = sum(columns), 124
    result = Image.new('RGB', (width, head + sum(TITLE + a + b + 2 * GAP for a, b in heights) + 24 + 32 * len(footer)), 'white')
    pen = ImageDraw.Draw(result)
    for index, renderer in enumerate(renderers):
        pen.text((lefts[index], 16), renderer, fill='black', font=label)
        pen.text((lefts[index], 54), versions[renderer]['version'], fill='#666666', font=small)
        pen.text((lefts[index], 82), OTHER_FONTS.get(renderer, ('STIX Two Math',))[0], fill='#666666', font=small)
    top = head
    for case, (above, below) in zip(cases, heights):
        pen.rectangle((0, top, width, top + TITLE - 8), fill='#f0f0f0')
        pen.text((PAD, top + 6), case['title'], fill='#444444', font=small)
        baseline = top + TITLE + GAP + above
        for index, renderer in enumerate(renderers):
            left = lefts[index]
            picture, box = drawn[renderer].get(case['id'], {}), boxes.get((case['id'], renderer))
            if box:
                result.paste(picture['image'].crop(box), (left, baseline - picture['baseline'] + box[1]))
            else:
                reason = unsupported(renderer, case) or picture.get('unsupported')
                pen.text((left, baseline - 34), 'not supported' if reason else 'error', fill='#888888' if reason else 'red', font=small)
                # Wrapped by words, so that a long reason stays in its column.
                lines, words = [''], (reason or picture.get('error', 'no drawing')).split()
                for word in words:
                    joined = f'{lines[-1]} {word}'.strip()
                    if pen.textlength(joined, font=small) > columns[index] - 2 * PAD and lines[-1]:
                        lines.append(word)
                    else:
                        lines[-1] = joined
                pen.text((left, baseline - 8), '\n'.join(lines), fill='#888888', font=small)
        top = baseline + below + GAP
    for number, line in enumerate(footer):
        pen.text((PAD, top + 16 + 32 * number), line, fill='#666666', font=small)
    return result


def pair_sheet(pairs, drawn, versions):
    """A row for each pair of a renderer and a formula, with Math Motif's drawing at the right on the same
    baseline. The pixels are the renderers' own."""
    label = ImageFont.truetype(LABEL_FONT, 30)
    rows, widest = [], 0
    for renderer, case in pairs:
        pictures = [drawn[name].get(case['id'], {}) for name in (renderer, 'Math Motif')]
        boxes = [ink(p['image']) if 'image' in p else None for p in pictures]
        if boxes[1] is None or ('image' in pictures[0] and boxes[0] is None):
            raise RendererError(f'{renderer} or Math Motif drew nothing for {case["id"]}')
        extents = [(p['baseline'], box) for p, box in zip(pictures, boxes) if box]
        above = max(baseline - box[1] for baseline, box in extents)
        below = max(box[3] - baseline for baseline, box in extents)
        widest = max([widest, *(box[2] - box[0] for _, box in extents)])
        rows.append((renderer, case, pictures, boxes, above, below))
    column, title, gap = widest + 2 * PAD, 56, 32
    result = Image.new('RGB', (2 * column, sum(title + above + below + 2 * gap for *_, above, below in rows)), 'white')
    pen, top = ImageDraw.Draw(result), 0
    for renderer, case, pictures, boxes, above, below in rows:
        pen.rectangle((0, top, 2 * column, top + title - 1), fill='#f0f0f0')
        pen.text((PAD, top + 11), f'{renderer} {versions[renderer]["version"]}', fill='black', font=label)
        pen.text((column + PAD, top + 11), 'Math Motif', fill='black', font=label)
        baseline = top + title + gap + above
        for left, picture, box in zip((PAD, column + PAD), pictures, boxes):
            if box:
                result.paste(picture['image'].crop(box), (left, baseline - picture['baseline'] + box[1]))
            else:
                reason = unsupported(renderer, case) or picture.get('unsupported')
                pen.text((left, top + title + gap + (above + below) // 2), 'not supported' if reason else 'error',
                         fill='#666666' if reason else 'red', font=label, anchor='lm')
        bottom = baseline + below + gap
        pen.line((column, top + title, column, bottom - 1), fill='#dddddd', width=2)
        top = bottom
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--all', action='store_true', help="draw every formula with every renderer, and leave the README's picture alone")
    parser.add_argument('--output', type=Path, default=ROOT / '.build/contact-sheet', help='directory for the sheet, the report and the drawings')
    parser.add_argument('--native', help='a built MathMLExternalRender to run in place of `swift run`')
    args = parser.parse_args(argv)

    if not compare.FONT.exists():
        raise SystemExit(f'{compare.FONT} not found')
    cases = [{**c, 'native': compare.ET.tostring(compare.document(c, c['markup']), encoding='unicode')}
             for c in FORMULAS if args.all or c['id'] in {formula for _, formula in PAIRS}]
    # Whether the sheet shows a renderer's drawing of a formula.
    shown = lambda r, c: args.all or r == 'Math Motif' or (r, c['id']) in PAIRS
    for case in cases:
        case['reference'] = case['native']
    args.output.mkdir(parents=True, exist_ok=True)
    renderers, absent, drawn, versions = [], {}, {}, {}
    for renderer in [r for r in RENDERERS if any(shown(r, c) for c in cases)]:
        reason = missing(renderer)
        if reason:
            absent[renderer] = reason
            continue
        renderers.append(renderer)
        drawn[renderer], versions[renderer] = draw(
            renderer, [c for c in cases if shown(renderer, c) and not unsupported(renderer, c)], args.output, args.native)
        print(f'{renderer}: {json.dumps(versions[renderer])}')

    font = compare.font_record()
    others = [r for r in renderers if r in OTHER_FONTS and any('image' in p for p in drawn[r].values())]
    footer = [f'STIX Two Math {font.get("version", "").lower()} at {SIZE} points in every drawing{" but these" if others else ""}, '
              f'{compare.SCALE} pixels to the point.']
    footer += [f'{r}, also at {SIZE} points: {OTHER_FONTS[r][0]}, {OTHER_FONTS[r][1]}.' for r in others]
    if 'MathJax' in renderers and any(experimental(c) for c in cases):
        footer.append('MathJax draws right-to-left and elementary math with an extension that it calls experimental.')
    if any(c['dir'] == 'rtl' for c in cases):
        footer.append(f'STIX Two Math has no Arabic letters; those are from {compare.FALLBACK}, or in MathJax from the browser.')
    footer += [f'Left out: {name} ({reason}).' for name, reason in absent.items()]
    pictures = {}
    if not args.all:
        by_id = {c['id']: c for c in cases}
        pictures['sheet.png'] = pair_sheet([(r, by_id[f]) for r, f in PAIRS if r in renderers], drawn, versions)
        pictures['sheet.png'].save(args.output / 'sheet.png', optimize=True)
    for part in range(0, len(cases) if args.all else 0, ROWS):
        name = 'sheet.png' if len(cases) <= ROWS else f'sheet-{part // ROWS + 1}.png'
        pictures[name] = sheet(cases[part:part + ROWS], renderers, drawn, versions, footer)
        pictures[name].save(args.output / name, optimize=True)
    errors = {f'{case["id"]}/{r}': drawn[r][case['id']]['error'] for case in cases for r in renderers
              if 'error' in drawn[r].get(case['id'], {})}
    report = {'renderers': versions, 'leftOut': absent,
              'otherFonts': {r: OTHER_FONTS[r][0] for r in renderers if r in OTHER_FONTS},
              'font': font, 'fallbackFont': compare.FALLBACK, 'fontSize': SIZE, 'pixelsPerPoint': compare.SCALE,
              'formulas': [{'id': c['id'], 'title': c['title'], 'markup': c['native'], 'tex': c['tex'],
                            'drawnBy': [r for r in renderers if shown(r, c)],
                            'notSupported': {r: reason for r in renderers if shown(r, c)
                                             if (reason := unsupported(r, c) or drawn[r].get(c['id'], {}).get('unsupported'))}}
                           for c in cases],
              'errors': errors}
    (args.output / 'report.json').write_text(json.dumps(report, indent=1, ensure_ascii=False) + '\n')
    for name, reason in absent.items():
        print(f'LEFT OUT {name}: {reason}')
    for name, reason in errors.items():
        print(f'ERROR {name}: {reason}')
    for name, picture in pictures.items():
        print(f'Sheet: {args.output / name} {picture.width} × {picture.height}')
    if errors or absent:
        if not args.all:
            print("The README's picture is unchanged, because a renderer is missing or failed.")
        return 1
    if not args.all:
        for name, target in (('sheet.png', README_SHEET), ('report.json', README_SHEET.with_suffix('.json'))):
            shutil.copyfile(args.output / name, target)
        print(f'README picture: {README_SHEET}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
