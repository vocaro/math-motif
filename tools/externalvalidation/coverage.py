#!/usr/bin/env python3
"""Measure how much of presentation MathML each renderer acts on, by the same rule for all.

It takes each element and attribute out of the tests of W3C's MathML test suite and looks for a
change in the drawing. Every comparison is between two drawings of one renderer, never between
renderers. See "Coverage of several renderers" in doc/developer-guide.md.
"""
import argparse
import base64
import collections
import concurrent.futures
import copy
import functools
import hashlib
import html
import io
import json
import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

import browser_page
import compare
import contact_sheet
import peers
import w3c_suite

RENDERERS = ['Math Motif', 'MathJax', 'Firefox', 'Safari', 'Chrome']
SIZE = 20                                  # points
# Pixels to the point. Half a point is two pixels, one more than `alike` takes for rounding. A check too large
# for a page in any renderer is drawn at the coarse scale by every renderer.
ZOOM, COARSE = 4, 2
PAGE = (4800, 2550)                        # pixels; Chrome paints only so tall a window
LEFT, TOP = 50, 40                         # points; where a formula starts in its cell
WHOLE = (1, 1)
# Cells across and down, for formulas without and with a stated width. One that does not fit gets a page.
GRIDS = {ZOOM: ((3, 2), (1, 2)), COARSE: (WHOLE, WHOLE)}
ATTEMPTS, PATIENCE = 3, 90                 # tries at a page, and the seconds after which a browser is taken to hang
WORKERS = 3                                # pages that one browser draws at a time
MARKER, BOTTOM = (0, 255, 0), (0, 255, 255)
IMAGE = (40, 30)                           # the gray block that every renderer gets for an `mglyph` picture
LEVEL = 48                                 # of 255: antialiasing below this is no difference
MATHJAX_BATCH, MATHJAX_MARKUP = 400, 2_000_000   # formulas and characters that one page converts; more fill the memory
MATHML = f'{{{compare.MATHML}}}'

# Suite probes
SKIPPED_FOLDERS = ('ErrorHandling',)       # markup in error, for which no drawing is prescribed
SKIPPED_ATTRIBUTES = {'id', 'xref', 'class', 'href'}   # no prescribed drawing
TOKENS = {'mi', 'mo', 'ms'}                 # `mn` is drawn as text is, so taking it out must not show
# Children that mean nothing outside their parent, and become rows with it.
INNER = {'mtable': {'mtr', 'mlabeledtr', 'mtd'}, 'mmultiscripts': {'mprescripts', 'none'},
         'mstack': {'msgroup', 'msrow', 'mscarries', 'mscarry', 'msline'},
         'mlongdiv': {'msgroup', 'msrow', 'mscarries', 'mscarry', 'msline'}}
LAYOUT = {'mfrac', 'msqrt', 'mroot', 'merror', 'mphantom', 'mfenced', 'menclose', 'msub', 'msup', 'msubsup', 'munder',
          'mover', 'munderover', 'maction', 'mspace', *INNER}


# What MathML Core (https://www.w3.org/TR/mathml-core/) also defines with an effect on the drawing. Its
# `ms` is drawn as text, and it gives `fence`, `separator`, `actiontype` and `selection` no effect.
CORE_ELEMENTS = {'math', 'mi', 'mn', 'mo', 'mtext', 'mspace', 'mrow', 'mfrac', 'msqrt', 'mroot', 'mstyle', 'merror', 'mpadded',
                 'mphantom', 'msub', 'msup', 'msubsup', 'munder', 'mover', 'munderover', 'mmultiscripts', 'mprescripts',
                 'mtable', 'mtr', 'mtd', 'maction', 'semantics'}
CORE_GLOBAL = {'dir', 'mathcolor', 'mathbackground', 'mathsize', 'displaystyle', 'scriptlevel', 'style'}
CORE_ATTRIBUTES = {
    'math': {'display'}, 'mi': {'mathvariant'}, 'mspace': {'width', 'height', 'depth'}, 'mfrac': {'linethickness'},
    'mo': {'form', 'stretchy', 'symmetric', 'largeop', 'movablelimits', 'lspace', 'rspace', 'minsize', 'maxsize'},
    'mpadded': {'width', 'height', 'depth', 'lspace', 'voffset'}, 'mtd': {'rowspan', 'columnspan'},
    'munder': {'accentunder'}, 'mover': {'accent'}, 'munderover': {'accent', 'accentunder'}}
LENGTHS = {'mathsize', 'width', 'height', 'depth', 'linethickness', 'lspace', 'rspace', 'minsize', 'maxsize', 'voffset'}
# Core has no named lengths, no numbers without a unit but zero, and a sign on `mpadded` is no increment.
CORE_LENGTH = re.compile(r'-?(\d+\.?\d*|\.\d+)(em|ex|px|in|cm|mm|pt|pc|%)|-?0*\.?0+', re.I)


def in_core(element, attribute, values):
    """Whether Core defines an element, or an attribute with each of its values in a test."""
    if element not in CORE_ELEMENTS:
        return False
    if not attribute:
        return True
    if attribute not in CORE_GLOBAL | CORE_ATTRIBUTES.get(element, set()):
        return False
    if attribute == 'mathvariant':
        return all(v.strip().lower() == 'normal' for v in values)
    return attribute not in LENGTHS or all(CORE_LENGTH.fullmatch(v.strip()) for v in values)


def local(element):
    return element.tag.rpartition('}')[2] if isinstance(element.tag, str) else ''


def normalized(text):
    """A document whose elements are all in the MathML namespace, without a prefix, and without
    attributes of other namespaces, which are private to the program that wrote them."""
    root = ET.fromstring(text)
    for element in root.iter():
        if isinstance(element.tag, str) and not element.tag.startswith('{'):
            element.tag = MATHML + element.tag
        for name in [name for name in element.attrib if name.startswith('{')]:
            del element.attrib[name]
    if local(root) != 'math':
        raise ValueError(f'the root is {local(root)}')
    return root


def serialized(root):
    return ET.tostring(root, encoding='unicode')


# What to compare

def without_attribute(root, element, attribute):
    root = copy.deepcopy(root)
    for found in root.iter():
        if local(found) == element:
            found.attrib.pop(attribute, None)
    return root


def without_element(root, element):
    """The document with an element's kind taken away: a token is text, and a layout is a row."""
    root = copy.deepcopy(root)
    for found in [e for e in root.iter() if local(e) == element]:
        if element in TOKENS:
            found.tag = f'{MATHML}mtext'
            continue
        for inner in found.iter():
            if inner is found or local(inner) in INNER.get(element, ()):
                inner.tag = f'{MATHML}mrow'
                inner.attrib.clear()
    return root


def suite_checks(test, root, width=None):
    """A check for each element and attribute of a test: taking it out must show, if it shows in any renderer."""
    original, checks, seen = serialized(root), [], set()
    for found in root.iter():
        name = local(found)
        features = [(name, '')] if name in TOKENS | LAYOUT else []
        features += [(name, a) for a in found.attrib if not a.startswith('{') and a not in SKIPPED_ATTRIBUTES]
        for feature in features:
            if feature in seen:
                continue
            seen.add(feature)
            changed = without_attribute(root, *feature) if feature[1] else without_element(root, name)
            checks.append({'id': f'{test}#{name}@{feature[1]}', 'test': test, 'feature': feature, 'first': original,
                           'second': serialized(changed),
                           'core': in_core(*feature, [e.get(feature[1]) for e in root.iter() if local(e) == name and feature[1] in e.attrib]),
                           'width': width})
    return checks


# Drawing

def host(root_text, width, images):
    """The markup for a web page: display math inline, which keeps its style, and images as data."""
    root = ET.fromstring(root_text)
    if root.get('display') == 'block':
        del root.attrib['display']
        root.set('style', f'display:inline math;math-style:normal;{root.get("style", "")}')
    return serialized(with_images(root, images))


def with_images(root, images):
    for element in root.iter():
        if local(element) == 'mglyph' and element.get('src') in images:
            element.set('src', images[element.get('src')])
    return root


def cells(formulas, grid):
    width, height = PAGE[0] // grid[0], PAGE[1] // grid[1]
    for index, formula in enumerate(formulas):
        yield formula, index % grid[0] * width, index // grid[0] * height


def page_style(zoom):
    return ('html,body{margin:0;background:#fff;color:#000}body>div{position:absolute;white-space:nowrap;'
            f'box-sizing:border-box;overflow:hidden;padding:{TOP * zoom}px 0 0 {LEFT * zoom}px}}'
            f'div>div{{zoom:{zoom};font-size:{SIZE}px;line-height:normal}}'
            'span.end{display:inline-block;width:2px;height:2px;margin-left:20px;background:#0f0}'
            'i{display:block;width:4px;height:4px;background:#0ff}')


def letters(cache):
    """The path and the pin of the font for the Arabic mathematical letters, which no font of macOS has.
    The W3C suite's tests are drawn with it too."""
    (name, pin), = json.loads(w3c_suite.PINS.read_text())['fonts'].items()
    if w3c_suite.get(cache, w3c_suite.FONTS + name, pin['sha256'], pin['url'])[1] is None:
        raise SystemExit(f'{name} is no longer served at {pin["url"]}')
    return w3c_suite.safe(cache, w3c_suite.FONTS + name), pin


@functools.cache
def font_style(letters_font):
    math, arabic = (base64.b64encode(font.read_bytes()).decode() for font in (compare.FONT, letters_font))
    return (f'@font-face{{font-family:Compared;src:url(data:font/otf;base64,{math})}}'
            # Only for these letters: the font would draw a word of plain ones without joining them.
            f'@font-face{{font-family:Letters;src:url(data:font/ttf;base64,{arabic});unicode-range:U+1EE00-1EEFF}}'
            f'div>div,math{{font-family:Compared,Letters,"{compare.FALLBACK}"}}')


def web_page(formulas, grid, style, zoom):
    # XHTML, so that a browser reads the markup as the XML that the other renderers get.
    # A cell hides what leaves it, so that no formula is taken for part of its neighbor. The last mark,
    # under the formula, then shows whether all of its height is there.
    size = f'width:{PAGE[0] // grid[0]}px;height:{PAGE[1] // grid[1]}px'
    body = ''.join(f'<div style="left:{x}px;top:{y}px;{size}"><div style="{f"width:{formula["width"]}px" if formula["width"] else ""}">'
                   f'{formula["hosted"]}<span class="end"></span></div><i></i></div>' for formula, x, y in cells(formulas, grid))
    return (f'<html xmlns="http://www.w3.org/1999/xhtml"><head><meta charset="utf-8"/><style>{html.escape(style + page_style(zoom), quote=False)}</style></head>'
            f'<body>{body}</body></html>')


def cut(whole, formulas, grid, zoom):
    """Each formula's cell with the marker of its end, or None where the formula leaves its cell."""
    width, height = PAGE[0] // grid[0], PAGE[1] // grid[1]
    for formula, x, y in cells(formulas, grid):
        cell = whole.crop((x, y, x + width, y + height))
        yield formula, cell if fits(cell, LEFT * zoom) else None


def marks(cell, color):
    """Where a cell has exactly this color, whose parts are 0 or 255."""
    parts = [part.point(lambda v, wanted=wanted: 255 * (v == wanted)) for part, wanted in zip(cell.split(), color)]
    return ImageChops.multiply(ImageChops.multiply(parts[0], parts[1]), parts[2]).getbbox()


def fits(cell, left):
    """Whether a formula is whole in its cell. Takes the mark under it away, which is no part of the drawing."""
    ink = ImageChops.invert(cell).convert('L').point(lambda v: 255 if v >= 40 else 0)
    box = ink.getbbox()
    if box is None or box[0] == 0 or box[1] == 0 or box[2] == cell.width or box[3] == cell.height:
        return False
    bottom = marks(cell, BOTTOM)
    if bottom is None or marks(cell, MARKER) is None:
        return False
    ImageDraw.Draw(cell).rectangle((left, bottom[3] - 4, left + 3, bottom[3] - 1), fill='white')
    return True


def draw_web(name, formulas, output, capture, style, zoom):
    """Pictures by formula. One that leaves its cell is drawn again on a page of its own."""
    pictures, large = {}, []
    small, wide = [f for f in formulas if not f['width']], [f for f in formulas if f['width']]

    def draw_page(grid, start, batch):
        stem = f'{name}-{grid[0]}x{grid[1]}-{start}'
        source, target = output / f'{stem}.xhtml', output / f'{stem}.png'
        source.write_text(web_page(batch, grid, style, zoom))
        for attempt in range(1, ATTEMPTS + 1):
            try:
                capture(source.resolve(), target.resolve(), *PAGE)
                break
            except subprocess.TimeoutExpired:
                print(f'{name}: {stem} hung, attempt {attempt} of {ATTEMPTS}', flush=True)
                if attempt == ATTEMPTS:
                    raise
        with Image.open(target) as image:
            whole = image.convert('RGB')
        if whole.size != PAGE:
            raise RuntimeError(f'{name} drew {whole.size} pixels, not {PAGE}')
        source.unlink()
        target.unlink()
        return [(formula, cell and packed(cell)) for formula, cell in cut(whole, batch, grid, zoom)]

    with concurrent.futures.ThreadPoolExecutor(WORKERS) as pool:
        for grid, wanted in (*zip(GRIDS[zoom], (small, wide)), (WHOLE, large)):
            count = grid[0] * grid[1]
            pages = [pool.submit(draw_page, grid, start, wanted[start:start + count]) for start in range(0, len(wanted), count)]
            for formula, picture in (drawn for page in pages for drawn in page.result()):
                if picture:
                    (output / f'{formula["key"]}.png').write_bytes(picture['png'])
                if picture is None and grid != WHOLE:
                    large.append(formula)
                else:
                    pictures[formula['key']] = picture or {'error': 'larger than a page', 'oversize': True}
    return pictures


def packed(image):
    """A picture without its white right and bottom, as PNG data, since thousands are kept."""
    box = ImageChops.invert(image).getbbox()
    data = io.BytesIO()
    image.crop((0, 0, box[2], box[3]) if box else (0, 0, 1, 1)).save(data, 'PNG')
    return {'png': data.getvalue()}


def draw_browser(name, formulas, output, images, letters_font, zoom):
    hosted = [{**f, 'hosted': host(f['markup'], f['width'], images)} for f in formulas]
    if name == 'Safari':
        program = output / 'webkit_snapshot'
        subprocess.run(['swiftc', '-swift-version', '6', str(compare.HERE / 'webkit_snapshot.swift'), '-o', str(program)],
                       check=True, timeout=600)

        def capture(source, target, width, height):
            subprocess.run([str(program), str(source), str(target), str(width), str(height)], stdin=subprocess.DEVNULL,
                           check=True, capture_output=True, timeout=PATIENCE)
    else:
        def capture(*arguments):
            compare.screenshot(name.lower(), *arguments, timeout=PATIENCE)
    return draw_web(name.lower(), hosted, output, capture, font_style(letters_font), zoom)


MATHJAX_SCRIPT = """
async function convertAll(formulas) {
  const results = {};
  for (const f of formulas) {
    try {
      const options = {display: f.width !== null, em: 20, ex: 9, containerWidth: f.width ?? 100000};
      const node = await MathJax.mathml2svgPromise(f.markup, options);
      const error = node.querySelector('[data-mjx-error]');
      if (error) throw new Error(error.getAttribute('data-mjx-error'));
      // The sizes are in the ex of the text around, which is stated above.
      const text = new XMLSerializer().serializeToString(node);
      results[f.key] = {html: text.replace(/(-?[\\d.]+)ex\\b/g, (_, n) => `${(n * 9).toFixed(4)}px`)};
    } catch (error) { results[f.key] = {error: String(error.message || error)}; }
  }
  // The drawings need these rules: without them, a table's frame is a black block.
  return {results, style: MathJax.startup.adaptor.textContent(MathJax.svgStylesheet())};
}"""


def batches(formulas):
    """The formulas in order, in lists of at most `MATHJAX_BATCH` with at most `MATHJAX_MARKUP`
    characters of markup. A longer one is on its own."""
    batch, length = [], 0
    for formula in formulas:
        if batch and (len(batch) == MATHJAX_BATCH or length + len(formula['markup']) > MATHJAX_MARKUP):
            yield batch
            batch, length = [], 0
        batch.append(formula)
        length += len(formula['markup'])
    if batch:
        yield batch


def draw_mathjax(formulas, output, images, zoom):
    configuration = copy.deepcopy(contact_sheet.MATHJAX)
    configuration['output'] |= {'displayOverflow': 'linebreak', 'linebreaks': {'inline': False}, 'matchFontHeight': False}
    folders = {name.rpartition('/')[2]: peers.folder(name) for name in contact_sheet.WEB['MathJax']}
    head = (f'<script>MathJax={json.dumps(configuration)}</script><script src="/mathjax/startup.js"></script>'
            f'<script>{MATHJAX_SCRIPT}</script>')
    made, own = {}, ''
    for wanted in batches(formulas):
        batch = [{'key': f['key'], 'width': f['width'], 'markup': serialized(with_images(ET.fromstring(f['markup']), images))}
                 for f in wanted]
        body = f'<script>MathJax.startup.promise.then(() => convertAll({contact_sheet.embedded(batch)})).then(report, fail)</script>'
        answer = browser_page.run('firefox', head, body, folders, timeout=300)
        made |= answer['results']
        own = answer['style']
    if 'data-frame' not in own:
        raise RuntimeError("MathJax's style sheet is missing")
    pictures = {key: result for key, result in made.items() if 'error' in result}
    drawable = [{**f, 'hosted': made[f['key']]['html']} for f in formulas if 'html' in made[f['key']]]
    # Its own style sheet, but with display math where the text around it puts it, as in the other pages.
    style = own + ('mjx-container{display:inline-block!important;margin:0!important;min-width:0!important}'
                   'mjx-container>svg{overflow:visible}mjx-assistive-mml{display:none}')
    return pictures | draw_web('mathjax', drawable, output, lambda *a: compare.screenshot('firefox', *a, timeout=PATIENCE), style, zoom)


def draw_native(formulas, output, sizes, font, zoom, executable=None):
    manifest, directory = output / 'manifest.json', output / 'mathmotif'
    cases = [{'id': f['key'], 'markup': f['markup'], 'fontSize': SIZE, 'scale': zoom}
             | ({'maximumWidth': f['width']} if f['width'] else {}) for f in formulas]
    path, pin = font
    # The renderer finds a font by its path from the manifest. CoreText then takes from it what the math font lacks.
    fonts = [{'path': os.path.relpath(path.resolve(), output.resolve()), 'postScriptName': pin['postScriptName'], 'sha256': pin['sha256']}]
    manifest.write_text(json.dumps({'cases': cases, 'fonts': fonts, 'images': {n: {'width': w, 'height': h} for n, (w, h) in sizes.items()}}))
    command = [executable] if executable else ['swift', 'run', '--jobs', '2', '-c', 'release', '--package-path',
                                               str(compare.HERE / 'renderer'), 'MathMLExternalRender']
    subprocess.run([*command, str(manifest), str(directory)], check=True)
    pictures = {}
    for result in json.loads((directory / 'mathmotif.json').read_text())['cases']:
        if 'error' in result:
            pictures[result['id']] = {'error': result['error'], 'oversize': 'Raster exceeds' in result['error']}
            continue
        # The same cell as a page's: the formula's box at one corner, and the marker after its end.
        with Image.open(directory / result['image']) as image:
            picture = image.convert('RGBA')
        left, mark = LEFT * zoom, 2 * zoom
        end, baseline = left + round((result['width'] + 20) * zoom), round(result['imageOrigin']['y'])
        cell = Image.new('RGBA', (max(left + picture.width, end + 2 * mark), max(picture.height, baseline) + 8), 'white')
        cell.alpha_composite(picture, (left - round(result['imageOrigin']['x']), 0))
        ImageDraw.Draw(cell).rectangle((end, baseline - mark, end + mark - 1, baseline - 1), fill=MARKER)
        pictures[result['id']] = packed(cell.convert('RGB'))
    return pictures


# Comparing

def alike(first, second):
    """Whether two pictures of one renderer show the same, but for antialiasing and one pixel of rounding."""
    if first == second:
        return True
    images = [Image.open(io.BytesIO(data)).convert('RGB') for data in (first, second)]
    size = tuple(max(i.size[axis] for i in images) + 2 for axis in (0, 1))
    canvases = []
    for image in images:
        canvas = Image.new('RGB', size, 'white')
        canvas.paste(image, (1, 1))
        canvases.append(canvas)
    for one, other in (canvases, canvases[::-1]):
        above = ImageChops.subtract(one, other.filter(ImageFilter.MaxFilter(3)))
        below = ImageChops.subtract(other.filter(ImageFilter.MinFilter(3)), one)
        if max(high for _, high in (*above.getextrema(), *below.getextrema())) > LEVEL:
            return False
    return True


def verdicts(checks, pictures):
    """For each check, True or False for alike, or None where the renderer did not draw both."""
    found = {}
    for check in checks:
        first, second = (pictures[key(check[side], check['width'])] for side in ('first', 'second'))
        found[check['id']] = alike(first['png'], second['png']) if 'png' in first and 'png' in second else None
    return found


def key(markup, width):
    return hashlib.sha256(f'{width}\n{markup}'.encode()).hexdigest()[:24]


def formulas_of(checks):
    found = {}
    for check in checks:
        for side in ('first', 'second'):
            name = key(check[side], check['width'])
            found[name] = {'key': name, 'markup': check[side], 'width': check['width']}
    return list(found.values())


def split(checks, oversize):
    """The checks of which both formulas fit, and the rest."""
    fitting, rest = [], []
    for check in checks:
        keys = {key(check[side], check['width']) for side in ('first', 'second')}
        (rest if oversize & keys else fitting).append(check)
    return fitting, rest


CONTROL = 'control-'


def controls(formulas, count=60):
    """Some formulas to draw a second time, elsewhere on a page: a renderer must draw them alike."""
    return [{**f, 'key': CONTROL + f['key'][:16], 'of': f['key']} for f in formulas[::max(1, len(formulas) // count)]]


def suite_scores(checks, found):
    """Scores for each renderer over the checks that show in at least one renderer (`all`), in at least
    two (`shared`, so that no renderer's own reaction counts), and over the `core` ones of the shared.
    `WithoutSwaps` leaves out the tokens turned into text, which need not look different."""
    acts = {name: {i for i, same in results.items() if same is False} for name, results in found.items()}
    count = collections.Counter(i for acted in acts.values() for i in acted)
    groups = {'all': [c for c in checks if count[c['id']]], 'shared': [c for c in checks if count[c['id']] > 1]}
    groups['core'] = [c for c in groups['shared'] if c['core']]
    for group in ('shared', 'core'):
        groups[f'{group}WithoutSwaps'] = [c for c in groups[group] if c['feature'][1] or c['feature'][0] not in TOKENS]
    scores = {name: {group: score(judged, acted) for group, judged in groups.items()}
              | {'alone': sorted(i for i in acted if count[i] == 1)} for name, acted in acts.items()}
    return scores


def score(judged, acted):
    tests, kinds = collections.defaultdict(set), collections.defaultdict(set)
    for check in judged:
        tests[check['test']].add(check['id'])
        kinds[check['feature']].add(check['id'])
    return {'checks': len(judged), 'checksActedOn': sum(c['id'] in acted for c in judged),
            'tests': len(tests), 'testsActedOnInFull': sum(ids <= acted for ids in tests.values()),
            'features': len(kinds), 'featuresActedOn': sum(bool(ids & acted) for ids in kinds.values()),
            'neverActedOn': sorted(' '.join(f).strip() for f, ids in kinds.items() if not ids & acted)}


# Running

def data_uri(content, kind):
    return f'data:{kind};base64,{base64.b64encode(content).decode()}'


def gray(width, height):
    data = io.BytesIO()
    Image.new('RGB', (width, height), '#808080').save(data, 'PNG')
    return data_uri(data.getvalue(), 'image/png')


def load_suite(arguments):
    cache = arguments.cache or w3c_suite.default_cache()
    pins = json.loads(w3c_suite.PINS.read_text())
    checks, images, sizes, skipped = [], {}, {}, {}
    for test in pins['tests']:
        if test.split('/')[0] in SKIPPED_FOLDERS or (arguments.only and not re.search(arguments.only, test)):
            continue
        if test + '.mml' not in pins['files']:
            skipped[test] = 'no source'
            continue
        try:
            root = normalized(w3c_suite.markup(cache, test))
        except (ET.ParseError, ValueError) as error:
            skipped[test] = str(error)
            continue
        checks += suite_checks(test, root, w3c_suite.WIDTH if w3c_suite.NEEDS_WIDTH.search(test) else None)
        for path in w3c_suite.images(cache, test):
            images[Path(path).name], sizes[Path(path).name] = gray(*IMAGE), IMAGE
    return checks, images, sizes, skipped


def version(name):
    if name == 'MathJax':
        return peers.PINS['mathjax']['version']
    if name == 'Math Motif':
        git = lambda *a: subprocess.run(['git', '-C', str(compare.ROOT), *a], check=True, capture_output=True, text=True).stdout.strip()
        return git('rev-parse', '--short', 'HEAD') + (' modified' if git('status', '--porcelain', 'src') else '')
    compare.APPLICATIONS.setdefault('safari', contact_sheet.SAFARI)
    return compare.version(name.lower())


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('output', type=Path, help='directory for the report')
    parser.add_argument('--renderer', action='append', choices=RENDERERS, help='only these renderers; the report is then partial')
    parser.add_argument('--resume', action='store_true',
                        help='keep the pictures of a run that stopped, with the same renderers and version of this tool')
    parser.add_argument('--native', help='a built MathMLExternalRender to run in place of `swift run`')
    parser.add_argument('--only', help='a regular expression that test names must match; the report is then partial')
    parser.add_argument('--cache', type=Path, help="the fetched suite's directory")
    arguments = parser.parse_args(argv)
    names = arguments.renderer or RENDERERS
    absent = {n: reason for n in names if (reason := contact_sheet.missing(n))}
    if absent:
        raise SystemExit('\n'.join(f'{n}: {reason}' for n, reason in absent.items()))
    arguments.output.mkdir(parents=True, exist_ok=True)
    checks, images, sizes, skipped = load_suite(arguments)
    font = letters(arguments.cache or w3c_suite.default_cache())

    def work(name, formulas, zoom):
        """The pictures by formula at one scale, the formulas too large for it, and the controls that differ."""
        folder = arguments.output / name.lower().replace(' ', '-') / f'{zoom}-pixels'
        folder.mkdir(parents=True, exist_ok=True)
        repeated = controls(formulas)
        kept = {f['key']: {'png': file.read_bytes()} for f in formulas
                if arguments.resume and (file := folder / f'{f["key"]}.png').is_file()}
        wanted = [f for f in formulas if f['key'] not in kept] + repeated
        if name == 'Math Motif':
            pictures = draw_native(wanted, folder, sizes, font, zoom, arguments.native)
        elif name == 'MathJax':
            pictures = draw_mathjax(wanted, folder, images, zoom)
        else:
            pictures = draw_browser(name, wanted, folder, images, font[0], zoom)
        pictures |= kept
        unsteady = [c['of'] for c in repeated if 'png' in pictures[c['of']]
                    and not ('png' in pictures[c['key']] and alike(pictures[c['of']]['png'], pictures[c['key']]['png']))]
        for formula in formulas:
            if 'png' in pictures[formula['key']]:
                (folder / f'{formula["key"]}.png').write_bytes(pictures[formula['key']]['png'])
        print(f'{name}: drawn at {zoom} pixels, {len(unsteady)} of {len(repeated)} controls differ', flush=True)
        return pictures, {f['key'] for f in formulas if pictures[f['key']].get('oversize')}, unsteady

    found, errors, unsteady = {n: {} for n in names}, {n: {} for n in names}, collections.Counter()
    remaining, drawn_at = checks, {}
    for zoom in (ZOOM, COARSE):
        if not remaining:
            break
        formulas = formulas_of(remaining)
        print(f'{len(remaining)} checks of {len(formulas)} formulas at {zoom} pixels to the point', flush=True)
        with concurrent.futures.ThreadPoolExecutor(len(names)) as pool:
            results = dict(zip(names, pool.map(lambda name: work(name, formulas, zoom), names)))
        # What is too large for the page of one renderer is judged for none at this scale.
        oversize = set().union(*(large for _, large, _ in results.values()))
        fitting, remaining = split(remaining, oversize)
        drawn_at |= {c['id']: zoom for c in fitting}
        for name, (pictures, _, differ) in results.items():
            found[name] |= verdicts(fitting, pictures)
            errors[name] |= {f['key']: pictures[f['key']]['error'] for f in formulas_of(fitting) if 'error' in pictures[f['key']]}
            unsteady[name] += len(differ)
    # What is left is too large at both scales, which is a limit of this tool.
    judged = [c for c in checks if c['id'] in drawn_at]
    scores = suite_scores(judged, found)
    report = {'versions': {n: version(n) for n in names}, **compare.source_record(),
              'font': compare.font_record(), 'lettersFont': {'path': str(font[0]), 'sha256': font[1]['sha256']}, 'fontSize': SIZE,
              'checksByPixelsPerPoint': dict(collections.Counter(drawn_at.values())), 'scores': scores, 'skipped': skipped,
              'tooLarge': len(remaining), 'controlsThatDiffer': {n: unsteady[n] for n in names}}
    (arguments.output / 'report.json').write_text(json.dumps(report, indent=1, ensure_ascii=False) + '\n')
    details = {'checks': [{**c, 'first': key(c['first'], c['width']), 'second': key(c['second'], c['width']),
                           'pixelsPerPoint': drawn_at[c['id']], 'alike': {n: found[n][c['id']] for n in names}} for c in judged],
               'markup': {f['key']: f['markup'] for f in formulas_of(checks)}, 'errors': errors}
    (arguments.output / 'details.json').write_text(json.dumps(details, indent=1, ensure_ascii=False) + '\n')
    for name, groups in scores.items():
        for group in (g for g in groups if g != 'alone'):
            print(name, group, json.dumps({k: v for k, v in groups[group].items() if isinstance(v, int)}))
    return 1 if any(unsteady.values()) else 0


if __name__ == '__main__':
    sys.exit(main())
