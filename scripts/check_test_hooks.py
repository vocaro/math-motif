#!/usr/bin/env python3
"""Fail for a library or a package that has the hook of the panic tests, which no shipped one may have.

    scripts/check_test_hooks.py PATH...
    scripts/check_test_hooks.py --present LIBRARY...

A PATH is a file, a zip archive (an AAR, a NuGet package) or a folder, and what archives and folders hold is read
too. The hook, src/capi/src/hooks.rs, shows in a library's bytes in two ways: the name of its function, in the
symbols and the exports, and the message of its panic, which every guarded function then reaches and no linker
leaves out. With --present each LIBRARY must have both: that is run on the library of the panic tests, and shows
that this check would find them.
"""
import argparse
import io
from pathlib import Path
import sys
import zipfile

MARKS = {'the function math_motif_test_panic': b'math_motif_test_panic',
         'the message of its panic': b'a test asked for this panic'}
# The name of a limit, which every library has among its strings, also one that is stripped of its symbols. A check
# of files that hold no library would prove nothing.
LIBRARY = b'repeated-nodes'


def contents(name, data):
    """The bytes to read, each with its name: those of a file, and of what it holds if it is an archive."""
    yield name, data
    if data[:4] == b'PK\x03\x04':
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for member in archive.namelist():
                yield from contents(f'{name}: {member}', archive.read(member))


def files(path):
    if not path.exists():
        raise SystemExit(f'{path} does not exist')
    return sorted(file for file in path.rglob('*') if file.is_file()) if path.is_dir() else [path]


def is_library(data):
    # The header has the name too, as text.
    return LIBRARY in data and b'\0' in data


def marks(data):
    return [description for description, mark in MARKS.items() if mark in data]


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--present', action='store_true')
    parser.add_argument('paths', nargs='+', type=Path)
    options = parser.parse_args(arguments)
    failures, count = [], 0
    for path in options.paths:
        found = [(name, data) for file in files(path) for name, data in contents(str(file), file.read_bytes())]
        libraries = [name for name, data in found if is_library(data)]
        count += len(libraries)
        if not libraries:
            failures.append(f'{path} holds no library of Math Motif')
        if options.present:
            failures += [f'{name} lacks {mark}' for name, data in found for mark in MARKS if mark not in marks(data)]
        else:
            failures += [f'{name} has {mark}' for name, data in found for mark in marks(data)]
    for failure in failures:
        print(failure, file=sys.stderr)
    if failures:
        return 1
    print(f'{count} files with the library read: the hook of the panic tests is '
          + ('in each' if options.present else 'in none'))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
