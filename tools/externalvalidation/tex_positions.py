#!/usr/bin/env python3
"""Records where LuaTeX draws the parts of the formulas in tests/fixtures/core/tex-formulas.json.

Each `\\P{name}{...}` in a formula's `latex` is a part, as each element with an `id` is in its
`markup`. The tool typesets the formulas with STIX Two Math, reads every glyph and rule that LuaTeX
places, and writes the ink bounds of each part to tests/fixtures/core/tex-positions.json, which
src/core/tests/tex_positions.rs compares Math Motif with. See doc/developer-guide.md.
"""
import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
FIXTURES = ROOT / 'tests/fixtures/core'
FONT = Path('/System/Library/Fonts/Supplemental/STIXTwoMath.otf')
FONT_HASH = '3a5f3f26f40d5698b3c62dd085d48d6663696a3f80825aab8b553d5097518e8c'
UNMARKED = 'unmarked'

# At 10 points, LaTeX's own lengths hold, and unicode-math gives scripts their `ssty` forms, which it
# selects by size. The script sizes are the font's own percentages.
#
# Two lengths of LaTeX's are a document's to set, and not rules of placement. They have the values that
# MathML and Math Motif use, so that they do not move every part that follows a fraction or a column.
SETTINGS = {
    'nulldelimiterspace': ('0.8pt', "Math Motif's room beside a fraction, 0.08em; LaTeX's is 1.2pt"),
    'arraycolsep': ('4pt', "half of MathML's default columnspacing, 0.8em; LaTeX's is 5pt"),
}
PREAMBLE = r'''\documentclass{article}
\usepackage{amsmath}
\usepackage{unicode-math}
\DeclareMathSizes{10}{10}{7}{5.5}
\setmathfont{%(name)s}[Path=%(folder)s/]
\newattribute\mmpart
\directlua{dofile("positions.lua")}
\begin{document}
\setbox0\hbox{$x$}
%(settings)s
'''

LUA = r'''
local em = 65536 * 10
local out = assert(io.open("positions.tsv", "w"))
local part_attribute = luatexbase.registernumber("mmpart")
local walk

local function record(kind, n, left, bottom, right, top)
  local part = node.has_attribute(n, part_attribute) or 0
  out:write(string.format("%s\t%d\t%.5f\t%.5f\t%.5f\t%.5f\n", kind, part, left / em, bottom / em, right / em, top / em))
end

-- The bounds of a font's glyphs by index. A character's own description is not that of the glyph that
-- a feature, as `ssty` for scripts, puts in its place.
local bounds = {}

local function glyph(n, x, y)
  local f = font.getfont(n.font)
  if not bounds[n.font] then
    bounds[n.font] = {}
    for _, description in pairs(f.shared.rawdata.descriptions) do
      bounds[n.font][description.index] = description.boundingbox
    end
  end
  local box = assert(bounds[n.font][f.characters[n.char].index], "no bounds for a glyph")
  local scale = f.size / f.units_per_em
  if box[1] ~= box[3] and box[2] ~= box[4] then
    x, y = x + n.xoffset, y + n.yoffset
    record("glyph", n, x + box[1] * scale, y + box[2] * scale, x + box[3] * scale, y + box[4] * scale)
  end
end

local function extent(value, running) return value == -1073741824 and running or value end

-- `x` and `y` are the box's reference point, y up.
function walk(box, x, y)
  local vertical = node.type(box.id) == "vlist"
  local cx, cy = x, vertical and y + box.height or y
  for n in node.traverse(box.head) do
    local kind = node.type(n.id)
    if kind == "hlist" or kind == "vlist" then
      if vertical then
        cy = cy - n.height
        walk(n, x + n.shift, cy)
        cy = cy - n.depth
      else
        walk(n, cx, y - n.shift)
        cx = cx + n.width
      end
    elseif kind == "glyph" then
      glyph(n, cx, cy)
      cx = cx + n.width
    elseif kind == "rule" then
      local width = extent(n.width, box.width)
      local height, depth = extent(n.height, box.height), extent(n.depth, box.depth)
      if vertical then cy = cy - height end
      if width > 0 and height + depth > 0 then record("rule", n, cx, cy - depth, cx + width, cy + height) end
      if vertical then cy = cy - depth else cx = cx + width end
    elseif kind == "kern" then
      if vertical then cy = cy - n.kern else cx = cx + n.kern end
    elseif kind == "glue" then
      local size = node.effective_glue(n, box)
      if vertical then cy = cy - size else cx = cx + size end
    elseif kind == "disc" or kind == "unset" then
      error("unexpected " .. kind)
    end
  end
end

function measure(index)
  out:write("formula\t" .. index .. "\n")
  walk(tex.box[0], 0, 0)
  out:flush()
end
'''


def marked(latex):
    """The formula with each `\\P{name}{...}` as settings of the attribute, and the parts' names. A
    group around a part would change its spacing, so the attribute is set back instead."""
    names, open_parts, output, depth, at = [], [(0, None)], [], 0, 0
    while at < len(latex):
        if latex.startswith(r'\P{', at):
            end = latex.index('}', at)
            name = latex[at + 3:end]
            if name in names or name == UNMARKED or latex[end + 1] != '{':
                raise ValueError(f'Bad part {name!r} in {latex}')
            names.append(name)
            open_parts.append((len(names), depth))
            output.append(rf'\mmpart={len(names)} ')
            at = end + 2
            continue
        character = latex[at]
        if character == '\\':
            output.append(latex[at:at + 2])
            at += 2
            continue
        if character == '}' and open_parts[-1][1] == depth:
            open_parts.pop()
            output.append(rf'\mmpart={open_parts[-1][0]} ')
        else:
            depth += {'{': 1, '}': -1}.get(character, 0)
            output.append(character)
        at += 1
    if len(open_parts) > 1 or depth:
        raise ValueError(f'Unbalanced braces in {latex}')
    return ''.join(output), names


def document(formulas, font):
    pages = []
    for index, formula in enumerate(formulas):
        style = r'\displaystyle ' if formula['display'] else ''
        pages.append(rf'\setbox0\hbox{{$\mmpart=0 {style}{marked(formula["latex"])[0]}$}}\directlua{{measure({index})}}')
    settings = ' '.join(rf'\{name}={value}' for name, (value, _) in SETTINGS.items())
    return PREAMBLE % {'name': font.name, 'folder': font.parent, 'settings': settings} + '\n'.join(pages) + '\n\\end{document}\n'


def union(boxes):
    return [min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes)]


def positions(formulas, table):
    """The ink bounds of each part by formula: left, bottom, right and top in ems, x from the formula's
    leftmost ink and y up from its baseline."""
    ink, current = [], None
    for line in table.splitlines():
        fields = line.split('\t')
        if fields[0] == 'formula':
            current = {}
            ink.append(current)
        else:
            current.setdefault(int(fields[1]), []).append([float(value) for value in fields[2:]])
    if len(ink) != len(formulas):
        raise ValueError(f'TeX measured {len(ink)} of {len(formulas)} formulas')
    result = {}
    for formula, found in zip(formulas, ink):
        names = [UNMARKED, *marked(formula['latex'])[1]]
        missing = [name for index, name in enumerate(names) if index and index not in found]
        if missing:
            raise ValueError(f"{formula['id']}: TeX draws nothing for {', '.join(missing)}")
        origin = min(box[0] for boxes in found.values() for box in boxes)
        result[formula['id']] = {
            names[index]: [round(value - (0 if side % 2 else origin), 4) + 0.0 for side, value in enumerate(union(boxes))]
            for index, boxes in sorted(found.items())}
    return result


def run(formulas, font, keep=None):
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(keep or folder)
        folder.mkdir(parents=True, exist_ok=True)
        (folder / 'positions.lua').write_text(LUA)
        (folder / 'formulas.tex').write_text(document(formulas, font))
        done = subprocess.run(['lualatex', '--interaction=nonstopmode', '--halt-on-error', 'formulas.tex'], cwd=folder,
                              stdin=subprocess.DEVNULL, capture_output=True, text=True, errors='replace', timeout=300)
        if done.returncode:
            raise RuntimeError(done.stdout[-3000:])
        return positions(formulas, (folder / 'positions.tsv').read_text()), (folder / 'formulas.log').read_text(errors='replace')


def versions(log):
    """LuaTeX's version, and those of the format and the packages that set the mathematics."""
    engine = subprocess.run(['lualatex', '--version'], capture_output=True, text=True, check=True).stdout.splitlines()[0]
    found = {'engine': engine.removeprefix('This is ')}
    lines = log.splitlines()
    found['format'] = next(line for line in lines if line.startswith('LaTeX2e'))
    for kind, package in (('Package', 'unicode-math'), ('Package', 'amsmath'), ('Lua module', 'luaotfload')):
        start = f'{kind}: {package} '
        line = next(line for line in lines if line.startswith(start))
        found[package] = ' '.join(line.removeprefix(start).split()[:2])
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--formulas', type=Path, default=FIXTURES / 'tex-formulas.json')
    parser.add_argument('--output', type=Path, default=FIXTURES / 'tex-positions.json')
    parser.add_argument('--font', type=Path, default=FONT)
    parser.add_argument('--keep', type=Path, help="a folder for TeX's input and output")
    options = parser.parse_args()
    digest = hashlib.sha256(options.font.read_bytes()).hexdigest()
    if digest != FONT_HASH:
        sys.exit(f'{options.font}: SHA-256 {digest}, not the STIX Two Math that the tests use')
    formulas = json.loads(options.formulas.read_text())
    found, log = run(formulas, options.font, options.keep)
    lines = [f'  {json.dumps(name)}: {json.dumps(parts)}' for name, parts in found.items()]
    header = json.dumps({'versions': versions(log), 'fontSHA256': digest,
                         'settings': {name: f'{value}: {reason}' for name, (value, reason) in SETTINGS.items()}}, indent=1)[:-2]
    options.output.write_text(header + ',\n "formulas": {\n' + ',\n'.join(lines) + '\n }\n}\n')
    print(f'{len(found)} formulas in {options.output}')


if __name__ == '__main__':
    main()
