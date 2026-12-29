#!/usr/bin/env python3
"""Fetch the tests of W3C's MathML test suite and prepare them for rendering.

The suite is under the W3C Document License, so nothing from it is in the repository. `fetch`
downloads each file from w3.org and verifies it against `w3c-suite-pins.json`; the files are data,
and nothing in them is run. A test that needs letters no font of macOS has is drawn with the font
pinned for it, which `fetch` downloads and verifies too. With `--content` the tests are those of the
folders for Content MathML, which have pins, outcomes and a cache of their own. See "W3C MathML test
suite" in doc/developer-guide.md.
"""
import argparse
import concurrent.futures
import hashlib
import html
import html.entities
import json
import os
import pathlib
import re
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
RECORDS = HERE.parents[1] / "tests/fixtures/w3c-suite"
PINS = HERE / "w3c-suite-pins.json"
OUTCOMES = RECORDS / "w3c-suite-outcomes.json"
CONTENT_PINS = HERE / "w3c-content-pins.json"
CONTENT_OUTCOMES = RECORDS / "w3c-content-outcomes.json"
BASE = "https://www.w3.org/Math/testsuite/build/main/"
# The folders of the full suite's table of contents whose tests use Presentation MathML.
FOLDERS = ("Characters", "ErrorHandling", "General", "Presentation", "Topics", "TortureTests")
# The folders for Content MathML, whose tests `--content` takes.
CONTENT_FOLDERS = ("Content", "StrictContent")
LIMIT = 8 * 1024 * 1024
# Tests whose layout depends on the width of the page. The sample renderings have a page about 690
# pixels wide at a text size of about 16, which is this many points at the harness's 20.
WIDTH = 860
NEEDS_WIDTH = re.compile(r"Topics/LineBreak/|/mlabeledtr/|/mtableAwidth|/mtable2$|/mtableBgap1$"
                         r"|/nestedAwidth1$|/mspaceAbreak3$|/CSS/mspace/mspace-02$")


# The folder of the cache that has the pinned fonts.
FONTS = "fonts/"


def default_cache(content=False):
    name = "w3c-mathml-content-suite" if content else "w3c-mathml-suite"
    return pathlib.Path.home() / "Library/Caches/MathMotif" / name


# Seconds between the starts of two requests: w3.org answers a faster client with 429.
INTERVAL = 3.0
_turn = threading.Lock()
_next = 0.0


def wait_turn():
    global _next
    with _turn:
        time.sleep(max(0.0, _next - time.monotonic()))
        _next = time.monotonic() + INTERVAL


def download(path, url=None):
    """One file of the suite, or of `url`, or None where the server has none."""
    url = url or BASE + urllib.parse.quote(path)
    for attempt in range(10):
        pause = 2 ** attempt
        try:
            wait_turn()
            request = urllib.request.Request(url, headers={"User-Agent": "mathml-suite-fetch"})
            with urllib.request.urlopen(request, timeout=60) as response:
                data = response.read(LIMIT + 1)
            if len(data) > LIMIT:
                raise ValueError(f"{path} is larger than {LIMIT} bytes")
            return data
        except urllib.error.HTTPError as error:
            if error.code in (300, 404):  # 300: only files with similar names exist
                return None
            if error.headers.get("Cf-Mitigated") == "challenge":
                raise SystemExit(f"w3.org challenged the request for {path}: it is refusing automated "
                                 "requests from this address. Run the command again later; the files "
                                 "already fetched are kept.") from None
            if error.code not in (429, 500, 502, 503, 504) or attempt == 9:
                raise
            after = error.headers.get("Retry-After", "")
            pause = max(pause, int(after) if after.isdigit() else 60 * (error.code == 429))
            print(f"{error.code} for {path}; waiting {min(pause, 600)} s", file=sys.stderr, flush=True)
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            if attempt == 9:
                raise
        time.sleep(min(pause, 600))


def safe(cache, path):
    """`path` under `cache`; a name that would leave it is refused."""
    pure = pathlib.PurePosixPath(path)
    if pure.is_absolute() or ".." in pure.parts or not re.fullmatch(r"[A-Za-z0-9_./+-]+", path):
        raise ValueError(f"unsafe path in the suite: {path!r}")
    return cache / pure


def get(cache, path, expected=None, url=None):
    """The file from the cache, else from w3.org or `url`, checked against its pinned SHA-256."""
    target = safe(cache, path)
    data = target.read_bytes() if target.is_file() else None
    if data is None or (expected and hashlib.sha256(data).hexdigest() != expected):
        data = download(path, url)
        if data is None:
            return path, None
        if expected and hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f"{path} differs from its pin; the server has changed the file, so review it")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    return path, hashlib.sha256(data).hexdigest()


def get_all(cache, wanted, jobs=1):
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        return dict(pool.map(lambda item: get(cache, *item), wanted.items()))


def images(cache, test):
    """The paths of the images a test's `mglyph` elements name."""
    text = safe(cache, test + ".mml").read_text("utf-8", "replace")
    folder = pathlib.PurePosixPath(test).parent
    found = re.findall(r"<(?:\w+:)?mglyph\b[^>]*?\ssrc\s*=\s*[\"']([^\"']*)[\"']", text)
    return {str(folder / name) for name in found if re.fullmatch(r"[A-Za-z0-9_.-]+", name)}


def pin(cache):
    """Record the suite as w3.org serves it: its test list, and the hash of each file."""
    get(cache, "toc-full.xhtml")
    toc = safe(cache, "toc-full.xhtml").read_text("utf-8")
    listed = re.findall(r'href="([^"#]+)-full\.xhtml"', toc)
    tests = [name for name in dict.fromkeys(listed) if name.split("/")[0] in FOLDERS]
    content = [name for name in dict.fromkeys(listed) if name.split("/")[0] in CONTENT_FOLDERS]
    # The folders that matter most come first, so that a stopped run leaves the most useful part.
    order = ("Presentation", "Topics", "General", "ErrorHandling", "TortureTests", "Characters")
    wanted = {test + suffix: None for folder in order for suffix in (".mml", ".png")
              for test in tests if test.split("/")[0] == folder}
    files = get_all(cache, wanted)
    extra = {path: None for test in tests if files[test + ".mml"] for path in images(cache, test)}
    files.update(get_all(cache, extra))
    # The fonts are pinned by hand.
    pins = {"base": BASE, "license": "https://www.w3.org/copyright/document-license/",
            "fonts": json.loads(PINS.read_text())["fonts"], "tests": tests, "contentTests": content,
            "files": {path: digest for path, digest in sorted(files.items()) if digest},
            "missing": sorted(path for path, digest in files.items() if not digest)}
    PINS.write_text(json.dumps(pins, indent=1) + "\n")


def pin_content(cache):
    """Record the tests for Content MathML, which the suite's own pins list. Their sample renderings are
    not kept: their outcomes are judged from the markup."""
    pins = json.loads(PINS.read_text())
    files = get_all(cache, {test + ".mml": None for test in pins["contentTests"]})
    CONTENT_PINS.write_text(json.dumps({
        "base": BASE, "license": pins["license"], "tests": pins["contentTests"],
        "files": {path: digest for path, digest in sorted(files.items()) if digest},
        "missing": sorted(path for path, digest in files.items() if not digest)}, indent=1) + "\n")


def fetch(cache, markup_only=False, measure=False):
    pins = json.loads(PINS.read_text())
    wanted = {path: digest for path, digest in pins["files"].items()
              if path.endswith(".mml") or not (markup_only or measure)}
    files = get_all(cache, wanted)
    if measure:
        sources = {path for test in pins["tests"] if files.get(test + ".mml")
                   for path in images(cache, test) if path in pins["files"]}
        files.update(get_all(cache, {path: pins["files"][path] for path in sorted(sources)}))
    absent = sorted(path for path, digest in files.items() if not digest)
    if absent:
        raise ValueError(f"{len(absent)} pinned files are no longer served, such as {absent[0]}")
    print(f"{len(files)} pinned files of {len(pins['tests'])} tests are in {cache}")
    if not markup_only:
        for name, font in pins.get("fonts", {}).items():
            if get(cache, FONTS + name, font["sha256"], font["url"])[1] is None:
                raise ValueError(f"{name} is no longer served at {font['url']}")
    if not markup_only or PINS == CONTENT_PINS:
        manifest(cache, cache / "cases.json")


ENTITY = re.compile(r"&(?!(?:amp|lt|gt|quot|apos);)([A-Za-z][A-Za-z0-9]*);")


DOCTYPE = re.compile(r"<!DOCTYPE[^\[>]*(\[[^\]]*\])?\s*>")


def expand_entities(text):
    """The named entities of the MathML DTD as characters, which the package's parser does not
    load. HTML's table of named references holds the same names."""
    def character(match):
        value = html.entities.html5.get(match[1] + ";")
        return "".join(f"&#x{ord(c):X};" for c in value) if value else match[0]
    return ENTITY.sub(character, text)


def identifier(test):
    return re.sub(r"[^A-Za-z0-9_-]", "-", test.replace("/", "__"))


def markup(cache, test):
    text = safe(cache, test + ".mml").read_bytes()
    encoding = "utf-16" if text[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8"
    # The package refuses any document type declaration, and loads no DTD for the entity names.
    return expand_entities(DOCTYPE.sub("", text.decode(encoding, "replace").lstrip("\ufeff"), count=1))


def gallery(cache, rendered, only=None):
    """An index.html in `rendered`, MathMLExternalRender's output: the suite's sample rendering
    beside Math Motif's picture, with the outcome recorded for each test."""
    pins = json.loads(PINS.read_text())
    recorded = json.loads(OUTCOMES.read_text())["cases"] if OUTCOMES.is_file() else {}
    report = {case["id"]: case for case in json.loads((rendered / "mathmotif.json").read_text())["cases"]}
    rows = []
    for test in pins["tests"]:
        case = report.get(identifier(test))
        if case is None or (only and not re.search(only, test)):
            continue
        entry = recorded.get(test, {})
        ours = (f'<img src="{html.escape(case["image"])}" style="zoom:.3">' if "image" in case
                else html.escape(case.get("error", "")))
        sample = (f'<img src="{(cache / (test + ".png")).as_uri()}">' if test + ".png" in pins["files"] else "none")
        verdict = " ".join(str(entry.get(key, "")) for key in ("outcome", "judged", "issue", "note"))
        rows.append(f"<tr><th colspan=2>{html.escape(test)}: {html.escape(verdict)}</th></tr>"
                    f"<tr><td>{sample}</td><td>{ours}</td></tr>")
    (rendered / "index.html").write_text(
        "<!doctype html><meta charset=utf-8><title>W3C MathML test suite</title>"
        "<style>td,th{border:1px solid #999;padding:4px;text-align:left}img{max-width:45vw}</style>"
        "<p>Left: the suite's sample rendering. Right: Math Motif.</p><table>" + "".join(rows) + "</table>")
    print(f"{len(rows)} tests in {rendered / 'index.html'}")


def manifest(cache, output, only=None):
    """A manifest for MathMLExternalRender. `only` keeps the tests whose names it matches."""
    pins = json.loads(PINS.read_text())
    cases, pictures = [], {}
    # MathMLExternalRender finds a font by its path from the manifest, and checks its hash.
    folder = pathlib.Path(output).resolve().parent
    fonts = pins.get("fonts", {})
    located = {name: os.path.relpath(safe(cache, FONTS + name).resolve(), folder) for name in fonts}
    drawn_with = {test: located[name] for name, font in fonts.items() for test in font["tests"]}
    for test in pins["tests"]:
        if test + ".mml" not in pins["files"] or (only and not re.search(only, test)):
            continue
        case = {"id": identifier(test), "markup": markup(cache, test)}
        if test in drawn_with:
            case["font"] = drawn_with[test]
        if NEEDS_WIDTH.search(test):
            case["maximumWidth"] = WIDTH
        cases.append(case)
        for path in images(cache, test):
            if path in pins["files"]:
                size = image_size(safe(cache, path).read_bytes())
                if size:
                    pictures[pathlib.PurePosixPath(path).name] = {"width": size[0], "height": size[1]}
    document = {"cases": cases, "pinsSHA256": hashlib.sha256(PINS.read_bytes()).hexdigest()}
    used = {case["font"] for case in cases if "font" in case}
    if used:
        document["fonts"] = [{"path": located[name], "postScriptName": font["postScriptName"], "sha256": font["sha256"]}
                             for name, font in fonts.items() if located[name] in used]
    if pictures:
        document["images"] = pictures
    pathlib.Path(output).write_text(json.dumps(document))
    print(f"{len(cases)} cases in {output}")


def image_size(data):
    """The pixel size of a PNG or GIF image; `None` for anything else."""
    if data[:8] == b"\x89PNG\r\n\x1a\n":
        return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")
    if data[:6] in (b"GIF87a", b"GIF89a"):
        return int.from_bytes(data[6:8], "little"), int.from_bytes(data[8:10], "little")
    return None


def main():
    global PINS, OUTCOMES
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("command", choices=("fetch", "pin", "manifest", "gallery"))
    parser.add_argument("output", nargs="?", help="the manifest to write, or the rendered directory")
    parser.add_argument("--cache", type=pathlib.Path,
                        help="the directory of the fetched files, in place of the usual one or the one that "
                             "MATHML_W3C_SUITE names, or MATHML_W3C_CONTENT_SUITE with --content")
    parser.add_argument("--content", action="store_true", help="the tests for Content MathML")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--measure", action="store_true", help="omit gallery samples but keep formula images and fonts")
    mode.add_argument("--markup-only", action="store_true",
                        help="fetch the tests without any picture")
    parser.add_argument("--only", help="a regular expression that test names must match")
    arguments = parser.parse_args()
    variable = "MATHML_W3C_CONTENT_SUITE" if arguments.content else "MATHML_W3C_SUITE"
    cache = (arguments.cache or pathlib.Path(os.environ.get(variable) or default_cache(arguments.content))).resolve()
    if arguments.command == "pin" and arguments.content:
        return pin_content(cache)
    if arguments.content:
        PINS, OUTCOMES = CONTENT_PINS, CONTENT_OUTCOMES
    if arguments.command == "fetch":
        if arguments.only is not None:
            parser.error("--only applies to manifest and gallery, not fetch")
        fetch(cache, arguments.markup_only, arguments.measure)
    elif arguments.command == "pin":
        pin(cache)
    else:
        if not arguments.output:
            parser.error(f"{arguments.command} needs a path")
        if arguments.command == "gallery":
            gallery(cache, pathlib.Path(arguments.output).resolve(), arguments.only)
        else:
            manifest(cache, arguments.output, arguments.only)


if __name__ == "__main__":
    sys.exit(main())
