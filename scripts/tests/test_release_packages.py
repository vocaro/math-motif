"""Run the scripts that assemble a release's Android, Windows and NuGet packages on stand-ins for what they call."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path


SCRIPTS = Path(__file__).resolve().parents[1]
ABIS = ('arm64-v8a', 'x86_64')

# A program that the script calls. It records its name and arguments, fails if the test names it in FAIL, and
# otherwise does what the test gives it to do.
STAND_IN = '''#!{python}
import os, sys, zipfile
from pathlib import Path
name, arguments = {name!r}, sys.argv[1:]
with open(os.environ['CALLS'], 'a') as calls:
    calls.write(' '.join([name, *arguments]) + '\\n')
if os.environ.get('FAIL') == name:
    sys.exit(1)
{body}
'''


class Tree:
    """A folder that holds the script under test at its place in the repository, the backend options it reads,
    and stand-ins for the other programs. `bin` is first in the search path."""

    def __init__(self, test, script):
        temporary = tempfile.TemporaryDirectory()
        test.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.bin = self.root / 'bin'
        self.calls = self.root / 'calls'
        self.script = self.root / 'scripts' / script
        for name in (script, 'backend-options.sh'):
            self.file(f'scripts/{name}').write_bytes((SCRIPTS / name).read_bytes())
        self.script.chmod(0o755)
        for name in ('python', 'python3'):
            self.file(f'bin/{name}').write_text(f'#!/bin/sh\nexec "{sys.executable}" "$@"\n')
            (self.bin / name).chmod(0o755)
        self.file('LICENSE').write_text('license')
        for name in ('FONT.txt', 'NOTICES.md'):
            self.file(f'doc/licenses/{name}').write_text(name)

    def file(self, path):
        path = self.root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        return path

    def stand_in(self, path, body='', name=None):
        program = self.file(path)
        program.write_text(STAND_IN.format(python=sys.executable, name=name or program.stem, body=body))
        program.chmod(0o755)

    def run(self, *arguments, directory=None, **environment):
        self.calls.write_text('')
        env = {name: value for name, value in os.environ.items() if not name.startswith('MATH_MOTIF_')}
        env.update(PATH=f'{self.bin}:{os.environ["PATH"]}', CALLS=str(self.calls), **environment)
        return subprocess.run([str(self.script), *arguments], cwd=directory or self.root, env=env,
                              capture_output=True, text=True)

    def called(self):
        return self.calls.read_text().splitlines()

    def files(self, archive):
        with zipfile.ZipFile(self.root / archive) as packed:
            return {name: packed.read(name) for name in packed.namelist() if not name.endswith('/')}


class AndroidPackageTests(unittest.TestCase):
    def setUp(self):
        self.tree = tree = Tree(self, 'package-android.sh')
        tree.stand_in('scripts/build-android.sh')
        tree.stand_in('scripts/fetch-test-fonts.sh')
        tree.stand_in('scripts/maven_bundle.py')
        tree.stand_in('scripts/check_test_hooks.py')
        tree.stand_in('tools/rust/crate_licenses.py', '''
Path(arguments[arguments.index('--output') + 1]).write_text('crates')''')
        # Gradle leaves the AAR where the package's build does, with the native library for each of ABIS.
        tree.stand_in('bin/gradle', '''
if 'assembleRelease' in arguments:
    aar = Path('src/bindings/android/build/outputs/aar/math-motif-release.aar')
    aar.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(aar, 'w') as archive:
        for abi in os.environ['ABIS'].split():
            archive.writestr(f'jni/{abi}/libmath_motif.so', abi)''')

    def run_script(self, *arguments, abis=ABIS, **environment):
        return self.tree.run(*arguments, ABIS=' '.join(abis), **environment)

    def test_the_archive_holds_the_aar_the_license_and_the_notices(self):
        tree, root = self.tree, self.tree.root
        # A file of an earlier run is not in the archive.
        tree.file('dist/android/licenses/REMOVED.txt').write_text('stale')
        result = self.run_script('2.3.4', directory=root / 'scripts')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(tree.called(), [
            'build-android',
            'fetch-test-fonts src/target/test-fonts',
            'crate_licenses --target aarch64-linux-android --features mathml --features latex --features outline-ink'
            ' --output dist/android/licenses/RUST-CRATES.txt',
            f'gradle -p src/bindings/android -PperformanceProbe -PmathMotifVersion=2.3.4'
            f' -PmathMotifRustNotices={root}/dist/android/licenses/RUST-CRATES.txt'
            ' assembleRelease assembleReleaseAndroidTest publishReleasePublicationToStagingRepository',
            'gradle -p src/bindings/android/font-stix -PmathMotifVersion=2.3.4'
            ' publishReleasePublicationToStagingRepository',
            f'maven_bundle {root}/src/bindings/android/build/maven-staging 2.3.4'
            ' --aar dist/android/math-motif.aar --companion',
            f'check_test_hooks dist/android {root}/src/bindings/android/build/maven-staging',
        ])
        aar = (root / 'src/bindings/android/build/outputs/aar/math-motif-release.aar').read_bytes()
        self.assertEqual(tree.files('dist/math-motif-android.zip'), {
            'math-motif.aar': aar, 'LICENSE': b'license', 'licenses/FONT.txt': b'FONT.txt',
            'licenses/NOTICES.md': b'NOTICES.md', 'licenses/RUST-CRATES.txt': b'crates',
        })

    def test_the_notices_are_those_of_the_selected_backends(self):
        self.assertEqual(self.run_script('2.3.4', MATH_MOTIF_ENCODINGS='rust').returncode, 0)
        self.assertIn('crate_licenses --target aarch64-linux-android --features mathml --features latex --features outline-ink --features encodings'
                      ' --output dist/android/licenses/RUST-CRATES.txt', self.tree.called())

    def test_only_the_two_64_bit_libraries_are_archived(self):
        for abis in (ABIS[:1], ABIS[1:], (*ABIS, 'armeabi-v7a'), (*ABIS, 'x86')):
            with self.subTest(abis=abis):
                result = self.run_script('2.3.4', abis=abis)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((self.tree.root / 'dist/math-motif-android.zip').exists())

    def test_a_step_that_fails_stops_the_script(self):
        for step, later in (('build-android', 'fetch-test-fonts'), ('crate_licenses', 'gradle'),
                            ('gradle', 'maven_bundle'), ('maven_bundle', 'check_test_hooks'),
                            ('check_test_hooks', None)):
            with self.subTest(step=step):
                result = self.run_script('2.3.4', FAIL=step)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.tree.called()[-1].split()[0], step)
                self.assertNotIn(later, [call.split()[0] for call in self.tree.called()])
                self.assertFalse((self.tree.root / 'dist/math-motif-android.zip').exists())

    def test_the_version_is_required_and_numeric(self):
        for arguments in ([], ['v2.3.4'], ['2.3'], ['2.3.4-rc.1']):
            with self.subTest(arguments=arguments):
                result = self.run_script(*arguments)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.tree.called(), [])


class WindowsSDKTests(unittest.TestCase):
    TARGET = 'aarch64-pc-windows-msvc'

    def setUp(self):
        self.tree = tree = Tree(self, 'package-windows-sdk.sh')
        tree.stand_in('tools/rust/crate_licenses.py', '''
Path(arguments[arguments.index('--output') + 1]).write_text('crates')''')
        tree.stand_in('scripts/check_test_hooks.py')
        # CMake adds the package files to the SDK folder it is given.
        tree.stand_in('bin/cmake', '''
sdk = Path(next(argument for argument in arguments if argument.startswith('-DSDK_DIR=')).split('=', 1)[1])
(sdk / 'lib/cmake/MathMotif').mkdir(parents=True)
(sdk / 'lib/cmake/MathMotif/MathMotifConfig.cmake').write_text('config')''')
        for path in ('src/bindings/windows/cpp/include/math_motif.hpp', 'src/capi/include/math_motif.h',
                     'src/bindings/windows/native/include/math_motif_windows.h',
                     f'src/target/{self.TARGET}/release/math_motif_windows.dll',
                     f'src/target/{self.TARGET}/release/math_motif_windows.dll.lib'):
            tree.file(path).write_text(Path(path).name)

    def test_the_archive_is_the_sdk_and_the_runtime_folder_is_the_nuget_input(self):
        tree, root = self.tree, self.tree.root
        # Files of an earlier run are in neither.
        tree.file('dist/sdk/include/removed.h').write_text('stale')
        tree.file('dist/runtime/removed.dll').write_text('stale')
        result = tree.run(self.TARGET, 'win-arm64', '2.3.4', directory=root / 'scripts')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(tree.called(), [
            f'crate_licenses --manifest src/bindings/windows/native/Cargo.toml --target {self.TARGET}'
            ' --features mathml --features latex'
            ' --output dist/sdk/licenses/RUST-CRATES.txt',
            f'cmake -DSDK_DIR={root}/dist/sdk -DRID=win-arm64 -DVERSION=2.3.4'
            ' -P src/bindings/windows/cpp/cmake/package-sdk.cmake',
            'check_test_hooks dist/sdk dist/runtime',
        ])
        self.assertEqual(tree.files('dist/math-motif-win-arm64.zip'), {
            'include/math_motif.hpp': b'math_motif.hpp', 'include/math_motif.h': b'math_motif.h',
            'include/math_motif_windows.h': b'math_motif_windows.h',
            'lib/math_motif_windows.dll.lib': b'math_motif_windows.dll.lib',
            'bin/math_motif_windows.dll': b'math_motif_windows.dll',
            'lib/cmake/MathMotif/MathMotifConfig.cmake': b'config',
            'LICENSE': b'license', 'licenses/FONT.txt': b'FONT.txt', 'licenses/NOTICES.md': b'NOTICES.md',
            'licenses/RUST-CRATES.txt': b'crates',
        })
        self.assertEqual({path.name: path.read_bytes() for path in (root / 'dist/runtime').iterdir()},
                         {'math_motif_windows.dll': b'math_motif_windows.dll', 'RUST-CRATES.txt': b'crates'})

    def test_a_step_that_fails_stops_the_script(self):
        for step in ('crate_licenses', 'cmake', 'check_test_hooks'):
            with self.subTest(step=step):
                result = self.tree.run(self.TARGET, 'win-arm64', '2.3.4', FAIL=step)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.tree.called()[-1].split()[0], step)
                self.assertFalse((self.tree.root / 'dist/math-motif-win-arm64.zip').exists())

    def test_a_library_that_was_not_built_is_not_archived(self):
        result = self.tree.run('x86_64-pc-windows-msvc', 'win-x64', '2.3.4')
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.tree.called(), [])
        self.assertFalse((self.tree.root / 'dist/math-motif-win-x64.zip').exists())

    def test_the_target_the_runtime_and_a_numeric_version_are_required(self):
        for arguments in ([], [self.TARGET], [self.TARGET, 'win-arm64'], [self.TARGET, 'win-arm64', 'v2.3.4']):
            with self.subTest(arguments=arguments):
                result = self.tree.run(*arguments)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.tree.called(), [])
                self.assertFalse((self.tree.root / 'dist').exists())


class NuGetPackageTests(unittest.TestCase):
    NAMES = ('README.md', 'LICENSE', 'lib/net10.0/MathMotif.dll', 'runtimes/win-x64/native/math_motif_windows.dll',
             'runtimes/win-arm64/native/math_motif_windows.dll')

    def setUp(self):
        self.tree = tree = Tree(self, 'package-nuget.sh')
        tree.stand_in('scripts/verify_nuget_package.py')
        tree.stand_in('scripts/check_test_hooks.py')
        # What the script compares the packed README with.
        tree.file('scripts/nuget_readme.py').write_text(
            'from pathlib import Path\nGUIDE = Path(__file__).with_name("guide")\n'
            'def render(guide):\n    return guide.upper()\n')
        tree.file('scripts/guide').write_text('guide')
        # The pack leaves a package of the names it is given, with the README it is given.
        tree.stand_in('bin/dotnet', '''
output = Path(arguments[arguments.index('-o') + 1])
version = next(argument for argument in arguments if argument.startswith('-p:PackageVersion=')).split('=', 1)[1]
output.mkdir(exist_ok=True)
with zipfile.ZipFile(output / f'MathMotif.{version}.nupkg', 'w') as package:
    for name in os.environ['NAMES'].split():
        package.writestr(name, os.environ['README'] if name == 'README.md' else name)''')
        self.runtimes = tree.file('downloads/runtimes')
        self.runtimes.mkdir()

    def run_script(self, *arguments, names=NAMES, readme='GUIDE', **environment):
        return self.tree.run(*arguments, NAMES=' '.join(names), README=readme, **environment)

    def test_the_package_is_packed_from_the_runtimes_and_checked(self):
        tree, root = self.tree, self.tree.root
        # A package of an earlier run is not there to be taken for this one.
        tree.file('dist/MathMotif.2.3.3.nupkg').write_text('stale')
        result = self.run_script('2.3.4', 'runtimes', directory=root / 'downloads')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(tree.called(), [
            f'dotnet pack src/bindings/windows/dotnet/MathMotif -c Release -o dist -p:Version=2.3.4'
            f' -p:PackageVersion=2.3.4 -p:NativeArtifactDirectory={self.runtimes.resolve()}',
            'verify_nuget_package dist/MathMotif.2.3.4.nupkg 2.3.4',
            'check_test_hooks dist/MathMotif.2.3.4.nupkg',
        ])
        self.assertEqual([path.name for path in (root / 'dist').iterdir()], ['MathMotif.2.3.4.nupkg'])

    def test_a_package_that_fails_a_check_fails_the_script(self):
        runtimes = str(self.runtimes)
        self.assertEqual(self.run_script('2.3.4', runtimes).returncode, 0)
        self.assertNotEqual(self.run_script('2.3.4', runtimes, FAIL='dotnet').returncode, 0)
        self.assertEqual([call.split()[0] for call in self.tree.called()], ['dotnet'])
        self.assertNotEqual(self.run_script('2.3.4', runtimes, FAIL='verify_nuget_package').returncode, 0)
        self.assertNotEqual(self.run_script('2.3.4', runtimes, FAIL='check_test_hooks').returncode, 0)
        self.assertNotEqual(self.run_script('2.3.4', runtimes, readme='another guide').returncode, 0)
        for name in self.NAMES[1:]:
            with self.subTest(missing=name):
                names = [other for other in self.NAMES if other != name]
                self.assertNotEqual(self.run_script('2.3.4', runtimes, names=names).returncode, 0)

    def test_a_numeric_version_and_a_folder_of_runtimes_are_required(self):
        for arguments in ([], ['2.3.4'], ['v2.3.4', str(self.runtimes)], ['2.3.4', str(self.runtimes / 'missing')]):
            with self.subTest(arguments=arguments):
                result = self.run_script(*arguments)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.tree.called(), [])


if __name__ == '__main__':
    unittest.main()
