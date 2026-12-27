#!/usr/bin/env python3
"""Verify a staged Android Maven publication and assemble a signed Central Portal bundle."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile


GROUP_ID = 'com.vocaro'
GROUP = Path('com/vocaro')
ARTIFACT = 'math-motif'
STIX_ARTIFACT = 'math-motif-font-stix'
STIX_ASSET_DIRECTORY = 'assets/math-motif-font-stix/'
STIX_HASHES = {
    'STIXTwoMath-Regular.otf': '3a5f3f26f40d5698b3c62dd085d48d6663696a3f80825aab8b553d5097518e8c',
    'OFL.txt': '0c8825913b60d858aacdb33c4ca6660a7d64b0d6464702efbb19313f5765861a',
    'FONTLOG.txt': '72370ec269d5a7941ab4d45b3057599db771d119e3546ee516ddee8c3bff4204',
}
NAMESPACE = {'m': 'http://maven.apache.org/POM/4.0.0'}
ABIS = ('arm64-v8a', 'armeabi-v7a', 'x86_64')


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
    for name, expected in {'groupId': GROUP_ID, 'artifactId': ARTIFACT,
                           'version': version, 'packaging': 'aar'}.items():
        if pom.findtext(f'm:{name}', namespaces=NAMESPACE) != expected:
            raise ValueError(f'Incorrect POM {name}')
    for name in ('name', 'description', 'url', 'licenses', 'developers', 'scm', 'dependencies'):
        if pom.find(f'm:{name}', NAMESPACE) is None:
            raise ValueError(f'Missing POM {name}')
    verify_module(files[2], directory.name, files)
    with zipfile.ZipFile(files[0]) as archive:
        names = set(archive.namelist())
        if any(name.lower().endswith(('.otf', '.ttf', '.ttc')) for name in names):
            raise ValueError('Main AAR must not contain font binaries')
        expected = {f'jni/{abi}/libmath_motif.so' for abi in ABIS}
        if {name for name in names if name.startswith('jni/') and name.endswith('.so')} != expected:
            raise ValueError('AAR must contain the native library for exactly the three supported ABIs')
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


def verify_stix(repository, version):
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('Expected MAJOR.MINOR.PATCH')
    directory = repository / GROUP / STIX_ARTIFACT / version
    stem = f'{STIX_ARTIFACT}-{version}'
    files = [directory / f'{stem}{suffix}' for suffix in
             ('.aar', '.pom', '.module', '-sources.jar', '-javadoc.jar')]
    for file in files:
        if not file.is_file() or not file.stat().st_size:
            raise ValueError(f'Missing STIX publication file: {file}')
    pom = ET.parse(files[1]).getroot()
    for name, expected in {'groupId': GROUP_ID, 'artifactId': STIX_ARTIFACT,
                           'version': version, 'packaging': 'aar'}.items():
        if pom.findtext(f'm:{name}', namespaces=NAMESPACE) != expected:
            raise ValueError(f'Incorrect STIX POM {name}')
    for name in ('name', 'description', 'url', 'licenses', 'developers', 'scm'):
        if pom.find(f'm:{name}', NAMESPACE) is None:
            raise ValueError(f'Missing STIX POM {name}')
    if pom.findtext('m:licenses/m:license/m:name', namespaces=NAMESPACE) != 'SIL Open Font License 1.1':
        raise ValueError('STIX publication must declare the OFL')
    if pom.findall('m:dependencies/m:dependency', NAMESPACE):
        raise ValueError('STIX companion must not depend on other libraries')
    verify_module(files[2], directory.name, files)
    with zipfile.ZipFile(files[0]) as archive:
        names = set(archive.namelist())
        with zipfile.ZipFile(io.BytesIO(archive.read('classes.jar'))) as classes:
            if any(name.endswith('.class') for name in classes.namelist()):
                raise ValueError('STIX companion must not contain compiled classes')
        if any(name.startswith('jni/') for name in names):
            raise ValueError('STIX companion must not contain native libraries')
        assets = {name for name in names if name.startswith('assets/') and not name.endswith('/')}
        if assets != {STIX_ASSET_DIRECTORY + name for name in STIX_HASHES}:
            raise ValueError('STIX companion must contain exactly the font, license and changelog assets')
        for name, expected in STIX_HASHES.items():
            if hashlib.sha256(archive.read(STIX_ASSET_DIRECTORY + name)).hexdigest() != expected:
                raise ValueError(f'STIX companion has incorrect SHA-256 for {name}')
    for file in files[3:]:
        with zipfile.ZipFile(file) as archive:
            if not {'README.md', 'OFL.txt', 'FONTLOG.txt'} <= set(archive.namelist()):
                raise ValueError(f'STIX companion is missing provenance in {file.name}')
    return files


def verify_module(module, version, files):
    metadata = json.loads(module.read_text())
    component = metadata.get('component', {})
    artifact = module.parent.parent.name
    if any(component.get(key) != expected for key, expected in
           {'group': GROUP_ID, 'module': artifact, 'version': version}.items()):
        raise ValueError('Incorrect Gradle module coordinates')
    publication = {file.name: file for file in files}
    for variant in metadata['variants']:
        for entry in variant.get('files', []):
            file = publication.get(entry['name'])
            if file is None or entry['url'] != file.name:
                raise ValueError('Unexpected Gradle module artifact')
            raw = file.read_bytes()
            if entry['size'] != len(raw) or entry['sha256'] != hashlib.sha256(raw).hexdigest():
                raise ValueError('Incorrect Gradle module artifact size or checksum')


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
    parser.add_argument('--companion', action='store_true', help='Verify the optional STIX font publication too')
    parser.add_argument('--bundle', type=Path, help='Sign and zip the verified files')
    args = parser.parse_args()
    files = verify(args.repository, args.version, args.aar)
    if args.companion:
        files += verify_stix(args.repository, args.version)
    if args.bundle:
        bundle(args.repository, files, args.bundle)
    print(f'Verified {len(files)} Maven publication files for {args.version}')


if __name__ == '__main__':
    main()
