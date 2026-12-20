#!/usr/bin/env python3
"""Validate a Math Motif NuGet release package before distribution."""

import argparse
from pathlib import Path
import struct
import xml.etree.ElementTree as ET
import zipfile


MACHINES = {'win-x64': 0x8664, 'win-arm64': 0xAA64}


def pe_machine(data):
    if len(data) < 64 or data[:2] != b'MZ':
        raise ValueError('Native DLL is not a PE image')
    offset = struct.unpack_from('<I', data, 0x3C)[0]
    if offset + 6 > len(data) or data[offset:offset + 4] != b'PE\0\0':
        raise ValueError('Native DLL has no PE header')
    return struct.unpack_from('<H', data, offset + 4)[0]


def verify(package, version):
    with zipfile.ZipFile(package) as archive:
        files = archive.namelist()
        if len(files) != len(set(files)):
            raise ValueError('Package has duplicate entries')
        metadata = ET.fromstring(archive.read('MathMotif.nuspec')).find('{*}metadata')
        for field, expected in [('id', 'MathMotif'), ('version', version),
                                ('readme', 'README.md'), ('license', 'LICENSE')]:
            if metadata.findtext('{*}' + field) != expected:
                raise ValueError(f'Unexpected package {field}; expected {expected}')
        required = {'lib/net10.0/MathMotif.dll', 'LICENSE', 'README.md',
                    'licenses/THIRD_PARTY_NOTICES.md', 'licenses/Windows-x64-Rust-crates.txt',
                    'licenses/Windows-ARM64-Rust-crates.txt'}
        for file in sorted(required):
            if not archive.read(file):
                raise ValueError(f'Empty package file: {file}')
        for rid, expected_machine in MACHINES.items():
            dll = archive.read(f'runtimes/{rid}/native/math_motif_windows.dll')
            if pe_machine(dll) != expected_machine:
                raise ValueError(f'Native DLL for {rid} is the wrong architecture')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('package', type=Path)
    parser.add_argument('version')
    args = parser.parse_args()
    verify(args.package, args.version)
    print(f'{args.package}: MathMotif {args.version}, both Windows runtimes and notices verified')
