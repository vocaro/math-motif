#!/usr/bin/env python3
"""Verify a staged Android Maven publication and assemble a signed Central Portal bundle."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile


GROUP_ID = 'com.vocaro'
GROUP = Path('com/vocaro')
LEGACY_GROUP_ID = 'io.github.vocaro'
ARTIFACT = 'math-motif'
STIX_ARTIFACT = 'math-motif-font-stix'
STIX_ASSET_DIRECTORY = 'assets/math-motif-font-stix/'
STIX_HASHES = {
    'STIXTwoMath-Regular.otf': '3a5f3f26f40d5698b3c62dd085d48d6663696a3f80825aab8b553d5097518e8c',
    'OFL.txt': '0c8825913b60d858aacdb33c4ca6660a7d64b0d6464702efbb19313f5765861a',
    'FONTLOG.txt': '72370ec269d5a7941ab4d45b3057599db771d119e3546ee516ddee8c3bff4204',
}
NAMESPACE = {'m': 'http://maven.apache.org/POM/4.0.0'}
ABIS = ('arm64-v8a', 'armeabi-v7a', 'x86_64', 'x86')


def verify(repository, version, aar=None, group_id=GROUP_ID):
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('Expected MAJOR.MINOR.PATCH')
    directory = repository / Path(*group_id.split('.')) / ARTIFACT / version
    stem = f'{ARTIFACT}-{version}'
    files = [directory / f'{stem}{suffix}' for suffix in
             ('.aar', '.pom', '.module', '-sources.jar', '-javadoc.jar')]
    for file in files:
        if not file.is_file() or not file.stat().st_size:
            raise ValueError(f'Missing publication file: {file}')
    pom = ET.parse(files[1]).getroot()
    for name, expected in {'groupId': group_id, 'artifactId': ARTIFACT,
                           'version': version, 'packaging': 'aar'}.items():
        if pom.findtext(f'm:{name}', namespaces=NAMESPACE) != expected:
            raise ValueError(f'Incorrect POM {name}')
    for name in ('name', 'description', 'url', 'licenses', 'developers', 'scm', 'dependencies'):
        if pom.find(f'm:{name}', NAMESPACE) is None:
            raise ValueError(f'Missing POM {name}')
    verify_module(files[2], group_id, directory.name, files)
    with zipfile.ZipFile(files[0]) as archive:
        names = set(archive.namelist())
        if any(name.lower().endswith(('.otf', '.ttf', '.ttc')) for name in names):
            raise ValueError('Main AAR must not contain font binaries')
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


def verify_stix(repository, version, group_id=GROUP_ID):
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('Expected MAJOR.MINOR.PATCH')
    directory = repository / Path(*group_id.split('.')) / STIX_ARTIFACT / version
    stem = f'{STIX_ARTIFACT}-{version}'
    files = [directory / f'{stem}{suffix}' for suffix in
             ('.aar', '.pom', '.module', '-sources.jar', '-javadoc.jar')]
    for file in files:
        if not file.is_file() or not file.stat().st_size:
            raise ValueError(f'Missing STIX publication file: {file}')
    pom = ET.parse(files[1]).getroot()
    for name, expected in {'groupId': group_id, 'artifactId': STIX_ARTIFACT,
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
    verify_module(files[2], group_id, directory.name, files)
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


def verify_module(module, group_id, version, files):
    metadata = json.loads(module.read_text())
    component = metadata.get('component', {})
    artifact = module.parent.parent.name
    if any(component.get(key) != expected for key, expected in
           {'group': group_id, 'module': artifact, 'version': version}.items()):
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


def relocate_2_0(repository, version, aar):
    """Use the exact verified 2.0.0 release artifacts with the first public Maven coordinates."""
    if version != '2.0.0' or aar is None:
        raise ValueError('Relocation requires the published 2.0.0 AAR')
    legacy = verify(repository, version, aar, LEGACY_GROUP_ID)
    legacy += verify_stix(repository, version, LEGACY_GROUP_ID)
    destination = repository / GROUP
    if destination.exists():
        raise ValueError('Destination Maven group already exists')

    for source in legacy:
        artifact = source.parent.parent.name
        target = destination / artifact / version / source.name
        target.parent.mkdir(parents=True, exist_ok=True)
        if source.suffix == '.pom':
            # Preserve the Gradle metadata marker comment in the published POM.
            target.write_text(source.read_text().replace(
                f'<groupId>{LEGACY_GROUP_ID}</groupId>', f'<groupId>{GROUP_ID}</groupId>', 1))
        elif source.suffix == '.module':
            metadata = json.loads(source.read_text())
            metadata['component']['group'] = GROUP_ID
            target.write_text(json.dumps(metadata, indent=2) + '\n')
        elif source.name.endswith('-javadoc.jar') or (artifact == STIX_ARTIFACT and source.name.endswith('-sources.jar')):
            # The documentation artifacts include installation instructions.
            with zipfile.ZipFile(source) as old, zipfile.ZipFile(target, 'w') as new:
                for entry in old.infolist():
                    raw = old.read(entry)
                    if entry.filename in ('README.md', 'user-guide.md'):
                        raw = raw.replace(LEGACY_GROUP_ID.encode(), GROUP_ID.encode())
                    new.writestr(entry, raw)
        else:
            shutil.copyfile(source, target)
    verify(repository, version, aar)
    verify_stix(repository, version)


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
    parser.add_argument('--relocate-2-0', action='store_true', help='Relocate the verified 2.0.0 staging metadata before first publication')
    args = parser.parse_args()
    if args.relocate_2_0:
        relocate_2_0(args.repository, args.version, args.aar)
    files = verify(args.repository, args.version, args.aar)
    if args.companion:
        files += verify_stix(args.repository, args.version)
    if args.bundle:
        bundle(args.repository, files, args.bundle)
    print(f'Verified {len(files)} Maven publication files for {args.version}')


if __name__ == '__main__':
    main()
