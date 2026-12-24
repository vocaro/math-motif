#!/usr/bin/env python3
"""Draw selected formulas with Math Motif and other renderers side by side in one picture.

Without `--all` it draws the README's formulas and replaces the README's picture. With `--all` it
draws every formula, for review by eye, and leaves the README alone. See doc/developer-guide.md.
"""
import argparse
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

import compare
from contact_sheet_formulas import FORMULAS

ROOT = compare.ROOT
SIZE = 20                      # points; compare.SCALE pixels to the point
README_SHEET = ROOT / 'doc/renderings/contact-sheet.png'
# TeX sets the formulas at 10 of its points, for which LaTeX's spacing and unicode-math's choice of script
# glyphs are designed, and the pages are rasterized larger. The rest are the points of one page.
TEX_SIZE, TEX_WIDTH, TEX_HEIGHT, TEX_LEFT, TEX_BASELINE = 10, 150, 100, 5, 45
TEX_SCALE = SIZE * compare.SCALE // TEX_SIZE   # pixels to one of TeX's points, of which an inch has 72.27
PAD, GAP, TITLE = 28, 16, 44   # pixels
LABEL_FONT = '/System/Library/Fonts/Helvetica.ttc'
SAFARI = Path('/Applications/Safari.app')
RENDERERS = ['Math Motif', 'LuaTeX', 'XeTeX', 'Safari', 'Firefox', 'Chrome']
README_RENDERERS = ['Math Motif', 'LuaTeX', 'Safari', 'Firefox', 'Chrome']
TEX = {'LuaTeX': 'lualatex', 'XeTeX': 'xelatex'}
# Popular renderers that the tool does not draw, named in each run and report.
NOT_COMPARED = {name: 'the tool has no adapter for it' for name in ('MathJax', 'KaTeX', 'SwiftMath')}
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
    for name in UNSUPPORTED.get(renderer, ()):
        if re.search(rf'<{name}\b|\s{name}=', case['markup']):
            return f'no {name}'
    return None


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
    column = max([230, *(right - left for left, _, right, _ in boxes.values())]) + 2 * PAD
    heights = []
    for case in cases:
        extents = [(drawn[r][case['id']]['baseline'], boxes[case['id'], r]) for r in renderers if (case['id'], r) in boxes]
        heights.append((max(baseline - box[1] for baseline, box in extents), max(box[3] - baseline for baseline, box in extents)))
    width, head = column * len(renderers), 96
    result = Image.new('RGB', (width, head + sum(TITLE + a + b + 2 * GAP for a, b in heights) + 24 + 32 * len(footer)), 'white')
    pen = ImageDraw.Draw(result)
    for index, renderer in enumerate(renderers):
        pen.text((index * column + PAD, 16), renderer, fill='black', font=label)
        pen.text((index * column + PAD, 54), versions[renderer]['version'], fill='#666666', font=small)
    top = head
    for case, (above, below) in zip(cases, heights):
        pen.rectangle((0, top, width, top + TITLE - 8), fill='#f0f0f0')
        pen.text((PAD, top + 6), case['title'], fill='#444444', font=small)
        baseline = top + TITLE + GAP + above
        for index, renderer in enumerate(renderers):
            left = index * column + PAD
            picture, box = drawn[renderer].get(case['id'], {}), boxes.get((case['id'], renderer))
            if box:
                result.paste(picture['image'].crop(box), (left, baseline - picture['baseline'] + box[1]))
            else:
                reason = unsupported(renderer, case)
                pen.text((left, baseline - 34), 'not supported' if reason else 'error', fill='#888888' if reason else 'red', font=small)
                # Wrapped by words, so that a long reason stays in its column.
                lines, words = [''], (reason or picture.get('error', 'no drawing')).split()
                for word in words:
                    joined = f'{lines[-1]} {word}'.strip()
                    if pen.textlength(joined, font=small) > column - 2 * PAD and lines[-1]:
                        lines.append(word)
                    else:
                        lines[-1] = joined
                pen.text((left, baseline - 8), '\n'.join(lines), fill='#888888', font=small)
        top = baseline + below + GAP
    for number, line in enumerate(footer):
        pen.text((PAD, top + 16 + 32 * number), line, fill='#666666', font=small)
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
             for c in FORMULAS if args.all or c['readme']]
    for case in cases:
        case['reference'] = case['native']
    args.output.mkdir(parents=True, exist_ok=True)
    renderers, absent, drawn, versions = [], {}, {}, {}
    for renderer in RENDERERS if args.all else README_RENDERERS:
        reason = missing(renderer)
        if reason:
            absent[renderer] = reason
            continue
        renderers.append(renderer)
        drawn[renderer], versions[renderer] = draw(
            renderer, [c for c in cases if not unsupported(renderer, c)], args.output, args.native)
        print(f'{renderer}: {json.dumps(versions[renderer])}')

    font = compare.font_record()
    footer = [f'STIX Two Math at {SIZE} points in every column, {compare.SCALE} pixels to the point. {font.get("version", "")}']
    if any(c['dir'] == 'rtl' for c in cases):
        footer.append(f'The font has no Arabic letters; those are from {compare.FALLBACK}.')
    footer += [f'Left out: {name} ({reason}).' for name, reason in absent.items()]
    picture = sheet(cases, renderers, drawn, versions, footer)
    picture.save(args.output / 'sheet.png', optimize=True)
    errors = {f'{case["id"]}/{r}': drawn[r][case['id']]['error'] for case in cases for r in renderers
              if 'error' in drawn[r].get(case['id'], {})}
    report = {'renderers': versions, 'leftOut': absent, 'notCompared': NOT_COMPARED,
              'font': font, 'fallbackFont': compare.FALLBACK, 'fontSize': SIZE, 'pixelsPerPoint': compare.SCALE,
              'formulas': [{'id': c['id'], 'title': c['title'], 'markup': c['native'], 'tex': c['tex'],
                            'notSupported': {r: unsupported(r, c) for r in renderers if unsupported(r, c)}} for c in cases],
              'errors': errors}
    (args.output / 'report.json').write_text(json.dumps(report, indent=1, ensure_ascii=False) + '\n')
    for name, reason in {**absent, **NOT_COMPARED}.items():
        print(f'LEFT OUT {name}: {reason}')
    for name, reason in errors.items():
        print(f'ERROR {name}: {reason}')
    print(f'Sheet: {args.output / "sheet.png"} {picture.width} × {picture.height}')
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
