#!/usr/bin/env python3
"""Verify a staged Android Maven publication and assemble a signed Central Portal bundle."""
import argparse
import hashlib
import io
import os
from pathlib import Path
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile


GROUP = Path('io/github/vocaro')
ARTIFACT = 'math-motif'
NAMESPACE = {'m': 'http://maven.apache.org/POM/4.0.0'}
ABIS = ('arm64-v8a', 'armeabi-v7a', 'x86_64', 'x86')


def verify(repository, version, aar=None):
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('Expected MAJOR.MINOR.PATCH')
    directory = repository / GROUP / ARTIFACT / version
    stem = f'{ARTIFACT}-{version}'
    files = [directory / f'{stem}{suffix}' for suffix in
             ('.aar', '.pom', '.module', '-sources.jar', '-javadoc.jar')]
    for file in files:
        if not file.is_file() or not file.stat().st_size:
            raise ValueError(f'Missing publication file: {file}')
    pom = ET.parse(files[1]).getroot()
    for name, expected in {'groupId': 'io.github.vocaro', 'artifactId': ARTIFACT,
                           'version': version, 'packaging': 'aar'}.items():
        if pom.findtext(f'm:{name}', namespaces=NAMESPACE) != expected:
            raise ValueError(f'Incorrect POM {name}')
    for name in ('name', 'description', 'url', 'licenses', 'developers', 'scm', 'dependencies'):
        if pom.find(f'm:{name}', NAMESPACE) is None:
            raise ValueError(f'Missing POM {name}')
    with zipfile.ZipFile(files[0]) as archive:
        names = set(archive.namelist())
        expected = {f'jni/{abi}/libmath_motif.so' for abi in ABIS}
        if {name for name in names if name.startswith('jni/') and name.endswith('.so')} != expected:
            raise ValueError('AAR must contain the native library for exactly the four supported ABIs')
        with zipfile.ZipFile(io.BytesIO(archive.read('classes.jar'))) as classes:
            notices = {'META-INF/math-motif/' + file for file in ('LICENSE', 'RUST-CRATES.txt', 'THIRD_PARTY_NOTICES.md')}
            if not notices <= set(classes.namelist()):
                raise ValueError('AAR is missing its license notices')
    if aar is not None and files[0].read_bytes() != aar.read_bytes():
        raise ValueError('Maven AAR differs from the release archive AAR')
    with zipfile.ZipFile(files[3]) as archive:
        if not any(name.endswith('MathLayout.kt') for name in archive.namelist()):
            raise ValueError('Sources JAR is missing the Kotlin layout source')
    with zipfile.ZipFile(files[4]) as archive:
        if 'user-guide.md' not in archive.namelist():
            raise ValueError('Documentation JAR is missing the user guide')
    return files


def bundle(repository, files, output):
    """Use the imported GPG key and sign every publication file, including Gradle metadata."""
    with tempfile.TemporaryDirectory() as temporary, zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED) as archive:
        for file in files:
            path = file.relative_to(repository).as_posix()
            raw = file.read_bytes()
            archive.writestr(path, raw)
            for algorithm in ('md5', 'sha1', 'sha256', 'sha512'):
                archive.writestr(f'{path}.{algorithm}', hashlib.new(algorithm, raw).hexdigest())
            signature = Path(temporary) / f'{file.name}.asc'
            subprocess.run(['gpg', '--batch', '--pinentry-mode', 'loopback', '--passphrase-fd', '0',
                            '--armor', '--detach-sign', '--output', str(signature), str(file)],
                           input=os.environ.get('MAVEN_GPG_PASSPHRASE', '').encode(), check=True)
            archive.write(signature, f'{path}.asc')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('repository', type=Path)
    parser.add_argument('version')
    parser.add_argument('--aar', type=Path, help='Require the exact AAR included in the release ZIP')
    parser.add_argument('--bundle', type=Path, help='Sign and zip the verified files')
    args = parser.parse_args()
    files = verify(args.repository, args.version, args.aar)
    if args.bundle:
        bundle(args.repository, files, args.bundle)
    print(f'Verified {len(files)} Maven publication files for {args.version}')


if __name__ == '__main__':
    main()
