#!/usr/bin/env python3
"""Fetch the pinned copies of MathJax, KaTeX and SwiftMath that contact_sheet.py and the timing tools run.

MathJax and KaTeX are the npm registry's own archives. The hash of each must match peer-pins.json
before it is unpacked in the user's cache folder, and nothing in it is run here. SwiftPM fetches
SwiftMath at the commit that tools/layoutperformance/swiftmath/macos/Package.swift names.
"""
import argparse
import base64
import hashlib
import io
import json
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from pathlib import Path

PINS = json.loads(Path(__file__).with_name('peer-pins.json').read_text())
SWIFTMATH = Path(__file__).resolve().parents[1] / 'layoutperformance/swiftmath/macos'
CACHE = Path.home() / 'Library/Caches/MathMotif/peers'


def folder(name, cache=CACHE):
    return cache / f'{name.lstrip("@").replace("/", "-")}-{PINS[name]["version"]}'


def missing(names, cache=CACHE):
    """Why the packages cannot be used, or None."""
    absent = [name for name in names if not (folder(name, cache) / 'package.json').exists()]
    return f'{" and ".join(absent)} not fetched; run peers.py' if absent else None


def verify(name, data):
    digest = 'sha512-' + base64.b64encode(hashlib.sha512(data).digest()).decode()
    if digest != PINS[name]['integrity']:
        raise ValueError(f'{name}: the archive has the hash {digest}, not {PINS[name]["integrity"]}')


def unpack(name, data, cache=CACHE):
    verify(name, data)
    cache.mkdir(parents=True, exist_ok=True)
    target = folder(name, cache)
    with tempfile.TemporaryDirectory(dir=cache) as scratch:
        with tarfile.open(fileobj=io.BytesIO(data)) as archive:
            archive.extractall(scratch, filter='data')
        shutil.rmtree(target, ignore_errors=True)
        (Path(scratch) / 'package').rename(target)
    return target


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.parse_args()
    for name, pin in PINS.items():
        if missing([name]):
            with urllib.request.urlopen(pin['source'], timeout=120) as response:
                unpack(name, response.read())
        print(f'{name} {pin["version"]}: {folder(name)}')
    subprocess.run(['swift', 'package', '--package-path', str(SWIFTMATH), 'resolve'], check=True, timeout=1800)
    print(f'SwiftMath: {SWIFTMATH / ".build/checkouts/SwiftMath"}')


if __name__ == '__main__':
    sys.exit(main())
