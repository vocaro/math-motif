import hashlib
import io
import json
import sys
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import maven_bundle


def jar(entries):
    result = io.BytesIO()
    with zipfile.ZipFile(result, 'w') as archive:
        for name, raw in entries.items():
            archive.writestr(name, raw)
    return result.getvalue()


class MavenBundleTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.repository = Path(self.temporary.name)
        self.version = '1.2.3'
        self.directory = self.repository / maven_bundle.GROUP / maven_bundle.ARTIFACT / self.version
        self.directory.mkdir(parents=True)
        self.stem = self.directory / f'math-motif-{self.version}'
        self.aar = self.directory / f'{self.stem.name}.aar'
        self.write_aar(maven_bundle.ABIS)
        self.pom = self.directory / f'{self.stem.name}.pom'
        self.pom.write_text('''<project xmlns="http://maven.apache.org/POM/4.0.0">
          <groupId>com.vocaro</groupId><artifactId>math-motif</artifactId>
          <version>1.2.3</version><packaging>aar</packaging><name>Math Motif</name>
          <description>Android math</description><url>https://github.com/vocaro/math-motif</url>
          <licenses/><developers/><scm/><dependencies/></project>''')
        self.write_module(self.directory / f'{self.stem.name}.module', 'math-motif')
        (self.directory / f'{self.stem.name}-sources.jar').write_bytes(jar({'MathLayout.kt': ''}))
        (self.directory / f'{self.stem.name}-javadoc.jar').write_bytes(jar({'user-guide.md': ''}))

    def write_module(self, path, artifact):
        path.write_text(json.dumps({'component': {'group': maven_bundle.GROUP_ID,
                                                  'module': artifact, 'version': self.version},
                                    'variants': []}))

    def write_aar(self, abis):
        entries = {f'jni/{abi}/libmath_motif.so': b'ELF' for abi in abis}
        notices = {'META-INF/math-motif/' + filename: 'license' for filename in
                   ('LICENSE', 'RUST-CRATES.txt', 'THIRD_PARTY_NOTICES.md')}
        entries['classes.jar'] = jar(notices)
        self.aar.write_bytes(jar(entries))

    def test_verified_bundle_signs_all_files_with_correct_checksums(self):
        files = maven_bundle.verify(self.repository, self.version, self.aar)
        self.assertEqual(len(files), 5)

        def fake_sign(command, **kwargs):
            Path(command[command.index('--output') + 1]).write_text('signature')

        output = self.repository / 'bundle.zip'
        with patch('maven_bundle.subprocess.run', side_effect=fake_sign) as sign:
            maven_bundle.bundle(self.repository, files, output)
            self.assertEqual(sign.call_count, 5)
        with zipfile.ZipFile(output) as archive:
            for file in files:
                name = file.relative_to(self.repository).as_posix()
                raw = archive.read(name)
                self.assertEqual(raw, file.read_bytes())
                self.assertEqual(archive.read(f'{name}.asc'), b'signature')
                for algorithm in ('md5', 'sha1', 'sha256', 'sha512'):
                    self.assertEqual(archive.read(f'{name}.{algorithm}').decode(),
                                     hashlib.new(algorithm, raw).hexdigest())

    def test_rejects_missing_abi(self):
        self.write_aar(maven_bundle.ABIS[:-1])
        with self.assertRaisesRegex(ValueError, 'three supported ABIs'):
            maven_bundle.verify(self.repository, self.version)

    def test_rejects_mismatched_release_aar_and_version(self):
        other_aar = self.repository / 'other.aar'
        other_aar.write_bytes(b'other')
        with self.assertRaisesRegex(ValueError, 'differs from the release'):
            maven_bundle.verify(self.repository, self.version, other_aar)
        self.pom.write_text(self.pom.read_text().replace('1.2.3', '9.9.9'))
        with self.assertRaisesRegex(ValueError, 'Incorrect POM version'):
            maven_bundle.verify(self.repository, self.version)

    def test_rejects_font_in_main_aar(self):
        with zipfile.ZipFile(self.aar, 'a') as archive:
            archive.writestr('assets/STIXTwoMath-Regular.otf', b'font')
        with self.assertRaisesRegex(ValueError, 'must not contain font binaries'):
            maven_bundle.verify(self.repository, self.version)

    def make_stix_companion(self):
        directory = self.repository / maven_bundle.GROUP / maven_bundle.STIX_ARTIFACT / self.version
        directory.mkdir(parents=True)
        stem = directory / f'{maven_bundle.STIX_ARTIFACT}-{self.version}'
        assets = {'STIXTwoMath-Regular.otf': b'font', 'OFL.txt': b'license', 'FONTLOG.txt': b'log'}
        hashes = {name: hashlib.sha256(raw).hexdigest() for name, raw in assets.items()}
        aar = directory / (stem.name + '.aar')
        aar.write_bytes(jar({**{maven_bundle.STIX_ASSET_DIRECTORY + name: raw for name, raw in assets.items()},
                             'classes.jar': jar({})}))
        (directory / (stem.name + '.pom')).write_text('''<project xmlns="http://maven.apache.org/POM/4.0.0">
          <groupId>com.vocaro</groupId><artifactId>math-motif-font-stix</artifactId>
          <version>1.2.3</version><packaging>aar</packaging><name>STIX</name><description>Font</description>
          <url>https://github.com/vocaro/math-motif</url><licenses><license><name>SIL Open Font License 1.1</name></license></licenses>
          <developers/><scm/></project>''')
        self.write_module(directory / (stem.name + '.module'), maven_bundle.STIX_ARTIFACT)
        for suffix in ('-sources.jar', '-javadoc.jar'):
            (directory / (stem.name + suffix)).write_bytes(jar({'README.md': '', 'OFL.txt': '', 'FONTLOG.txt': ''}))
        return aar, assets, hashes

    def test_verified_stix_companion_and_hash_mismatch(self):
        aar, assets, hashes = self.make_stix_companion()
        with patch('maven_bundle.STIX_HASHES', hashes):
            self.assertEqual(len(maven_bundle.verify_stix(self.repository, self.version)), 5)
            assets['OFL.txt'] = b'wrong'
            aar.write_bytes(jar({**{maven_bundle.STIX_ASSET_DIRECTORY + name: raw for name, raw in assets.items()},
                             'classes.jar': jar({})}))
            with self.assertRaisesRegex(ValueError, 'incorrect SHA-256 for OFL.txt'):
                maven_bundle.verify_stix(self.repository, self.version)

    def test_relocates_verified_2_0_artifacts_without_changing_aar(self):
        _, _, hashes = self.make_stix_companion()
        legacy_group = self.repository / 'io/github/vocaro'
        legacy_group.parent.mkdir(parents=True)
        shutil.move(self.repository / maven_bundle.GROUP, legacy_group)
        for artifact in (maven_bundle.ARTIFACT, maven_bundle.STIX_ARTIFACT):
            directory = legacy_group / artifact / self.version
            for file in list(directory.iterdir()):
                if file.suffix in ('.pom', '.module'):
                    contents = file.read_text().replace('com.vocaro', 'io.github.vocaro').replace(self.version, '2.0.0')
                    file.write_text(contents)
                file.rename(directory / file.name.replace(self.version, '2.0.0'))
            directory.rename(directory.with_name('2.0.0'))
        legacy_aar = legacy_group / maven_bundle.ARTIFACT / '2.0.0' / 'math-motif-2.0.0.aar'
        legacy_stix = legacy_group / maven_bundle.STIX_ARTIFACT / '2.0.0' / 'math-motif-font-stix-2.0.0.aar'
        with patch('maven_bundle.STIX_HASHES', hashes):
            maven_bundle.relocate_2_0(self.repository, '2.0.0', legacy_aar)
            files = maven_bundle.verify(self.repository, '2.0.0', legacy_aar)
            companion = maven_bundle.verify_stix(self.repository, '2.0.0')
            self.assertEqual(files[0].read_bytes(), legacy_aar.read_bytes())
            self.assertEqual(companion[0].read_bytes(), legacy_stix.read_bytes())
            with self.assertRaisesRegex(ValueError, 'Destination Maven group already exists'):
                maven_bundle.relocate_2_0(self.repository, '2.0.0', legacy_aar)
