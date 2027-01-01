import contextlib
import io
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import platform_gate as gate
from queuekeeper.lane_results import counted  # noqa: E402

SERIAL = 'emulator-5580'
# What two test binaries and the documentation tests print on the device.
RUST_LOG = ('test result: ok. 470 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.10s\n'
            'test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n'
            'test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.52s\n')


def words(command):
    """A command as a workflow writes it, from the root of the checkout."""
    return ' '.join(os.path.relpath(part, gate.ROOT) if isinstance(part, Path) else part for part in command)


class PlatformGateTests(unittest.TestCase):
    def test_queue_requires_the_platform_gate(self):
        config = json.loads((gate.ROOT / 'queuekeeper.json').read_text())
        self.assertIn('gate-platform', config['queue']['lanes'])
        lane = config['lanes']['gate-platform']
        self.assertIn('platform-gate-tools', lane.get('labels', []))
        self.assertNotIn('here', lane)

    def test_the_declared_toolchain_names_what_the_gate_uses(self):
        """A Mac is prepared and checked from the declaration, so a version that only the gate changes would leave
        it with other tools."""
        tools = json.loads((gate.ROOT / 'queuekeeper.json').read_text())['toolchains']['platform-gate-tools']['tools']
        for name, target in (('rust-for-windows', gate.MSVC), ('rust-for-android', gate.ANDROID_TARGET)):
            with self.subTest(name):
                self.assertIn(gate.RUST, tools[name]['install'])
                self.assertIn(target, tools[name]['install'])
                self.assertIn(f'/{gate.RUST}-', tools[name]['verify']['path'])
                self.assertTrue(tools[name]['verify']['path'].endswith(f'/{target}'))
        config = json.loads((gate.ROOT / 'queuekeeper.json').read_text())['toolchains']['platform-gate-tools']
        gradle = config['tools']['gradle']
        self.assertEqual((gradle['version'], gradle['verify']['version']), (gate.GRADLE, gate.GRADLE))
        self.assertTrue(gradle['url'].endswith(f'/gradle-{gate.GRADLE}-bin.zip'), gradle['url'])
        # The gate looks for it where the declaration puts it.
        self.assertEqual(Path(gradle['directory']).expanduser(), gate.GRADLE_HOME.parent)
        self.assertIn(gate.GRADLE_HOME / 'bin', [Path(path).expanduser() for path in config['paths']])
        build = (gate.ANDROID / 'build.gradle.kts').read_text()
        platform = re.search(r'compileSdk = (\d+)', build)[1]
        build_tools = re.search(r'buildToolsVersion = "([\d.]+)"', build)[1]
        plugin = re.search(r'id\("com\.android\.library"\) version "([\d.]+)"', build)[1]
        for name, package in (('android-ndk', f'ndk;{gate.NDK}'), ('android-platform', f'platforms;android-{platform}'),
                              ('android-build-tools', f'build-tools;{build_tools}')):
            with self.subTest(name):
                self.assertEqual(tools[name]['install'][-1], package)
                # In Homebrew's SDK folder or in Android Studio's, as the gate finds it.
                folder = '/' + package.replace(';', '/')
                self.assertEqual(sum(word.endswith(folder) for word in tools[name]['verify']['command']), 2)
        # Gradle runs offline, so its cache needs the package that the build names the plugin by, and the test
        # runner that only a run on a device fetches. Android numbers the runner 23 major versions ahead.
        major, rest = plugin.split('.', 1)
        cached = tools['android-gradle-plugin']['verify']['command']
        for package in (f'com.android.library.gradle.plugin/{plugin}', f'gradle-work-action/{int(major) + 23}.{rest}'):
            with self.subTest(package):
                self.assertEqual(sum(word.endswith(f'/{package}') for word in cached), 1)

    def gradle_in_path(self, script, installed=None):
        """What pinned_gradle answers with a gradle in PATH that is this shell script, and one installed where the
        declared toolchain puts it."""
        with tempfile.TemporaryDirectory() as directory:
            home = Path(directory) / 'installed'
            for path, text in ((Path(directory) / 'gradle', script), (home / 'bin/gradle', installed)):
                if text is not None:
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(f'#!/bin/sh\n{text}\n')
                    path.chmod(0o755)
            with mock.patch.object(gate, 'GRADLE_HOME', home), mock.patch.dict(os.environ, PATH=directory):
                try:
                    return gate.pinned_gradle().replace(directory, 'DIRECTORY')
                except gate.Unmeasured as error:
                    return error

    def test_the_gate_takes_only_the_pinned_gradle(self):
        pinned, other = (f"printf '\\n-----\\nGradle {version}\\n-----\\n'" for version in (gate.GRADLE, '1.2.3'))
        self.assertEqual(self.gradle_in_path(pinned), 'DIRECTORY/gradle')
        self.assertEqual(self.gradle_in_path(other, installed=pinned), 'DIRECTORY/installed/bin/gradle')
        for script, installed in ((other, None), (pinned, other)):
            refused = self.gradle_in_path(script, installed)
            self.assertIsInstance(refused, gate.Unmeasured)
            self.assertIn(f'is Gradle 1.2.3, and the gate needs {gate.GRADLE}', str(refused))
        for script in ('exit 1', 'echo no version', None):
            self.assertIsInstance(self.gradle_in_path(script), gate.Unmeasured)

    def test_portable_counts_must_report_success_and_nonzero_tests(self):
        self.assertEqual(gate.cpp_count('38 of 38 tests passed, 100 checks\n'), 38)
        self.assertEqual(gate.csharp_count('38 passed, 0 failed, 8 skipped (Windows only)\n'), (38, 8))
        for parse, negative in ((gate.cpp_count, ('0 of 0 tests passed, 0 checks', '2 of 3 tests passed, 10 checks', '')),
                                (gate.csharp_count, ('0 passed, 0 failed, 8 skipped (Windows only)',
                                                     '3 passed, 1 failed, 8 skipped (Windows only)', ''))):
            for text in negative:
                with self.subTest(text=text), self.assertRaises(gate.Failed):
                    parse(text)

    def test_the_csharp_tests_leave_no_compiler_server_running(self):
        ran = []

        def run(command, *, timeout, env=None):
            ran.append(words(command))
            return 0, '41 of 41 tests passed, 100 checks\n49 passed, 0 failed, 9 skipped (Windows only)\n'

        with mock.patch.object(gate, 'run', side_effect=run), \
                mock.patch.object(gate, 'executable', side_effect=lambda name: name), \
                mock.patch.object(gate, 'rust_tool', side_effect=lambda name: name), \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(gate.windows_tests(), '82 C++ and 98 C# tests passed; 9 C# tests require Windows')
        # The panic tests build nothing, so they start no compiler.
        self.assertEqual([command for command in ran if command.startswith('dotnet ')],
                         ['dotnet run --project src/bindings/windows/dotnet/MathMotif.Tests '
                          '--property:UseSharedCompilation=false',
                          'dotnet run --no-build --project src/bindings/windows/dotnet/MathMotif.Tests -- --panics'])

    def test_android_must_report_tests_and_no_failures_or_skips(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaises(gate.Failed):
                gate.android_count(root)
            path = root / 'TEST-emulator.xml'
            for attributes in ('tests="0"', 'tests="3" failures="1"', 'tests="3" errors="1"', 'tests="3" skipped="1"'):
                path.write_text(f'<testsuite {attributes}/>')
                with self.subTest(attributes=attributes), self.assertRaises(gate.Failed):
                    gate.android_count(root)
            path.write_text('<testsuite tests="53" failures="0" errors="0" skipped="0"/>')
            self.assertEqual(gate.android_count(root), 53)

    def test_android_suites_aggregate_and_report_the_expected_device(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'TEST-emulator.xml').write_text(
                '<testsuites tests="53" failures="0" errors="0" skipped="0">'
                '<testsuite tests="53"><properties><property name="device" value="emulator-5580"/>'
                '</properties></testsuite></testsuites>')
            self.assertEqual(gate.android_count(root, 'emulator-5580'), 53)
            with self.assertRaises(gate.Failed):
                gate.android_count(root, 'emulator-5582')


class AndroidRustTests(unittest.TestCase):
    """The workspace's Rust tests on the gate's emulator, as the hosted Android workflow builds and runs them."""

    @classmethod
    def setUpClass(cls):
        cls.workflow = (gate.ROOT / '.github/workflows/android.yml').read_text()

    def test_the_gate_runs_the_hosted_commands_for_its_emulators_abi(self):
        hosted = re.findall(r'^\s*(?:run: )?(scripts/android-cargo\.sh test .+)$', self.workflow, re.M)
        self.assertEqual([line.replace('x86_64-linux-android', gate.ANDROID_TARGET) for line in hosted],
                         [words(gate.rust_test_command('--no-run')), words(gate.rust_test_command())])
        # The ABI that the gate builds the package for and requires of its emulator.
        self.assertIn(f' arm64-v8a:{gate.ANDROID_TARGET}:', (gate.ROOT / 'scripts/build-android.sh').read_text())

    def test_the_tests_take_the_pinned_rust_and_the_hosted_requirements(self):
        with mock.patch.object(gate, 'rust_tool', side_effect=lambda name: f'/toolchain/bin/{name}'):
            environment = gate.rust_test_environment(Path('/sdk/ndk'), Path('/sdk/platform-tools/adb'))
        # Another Rust may come first in PATH, and its rustdoc cannot build the documentation tests for Android.
        self.assertEqual({name: environment[name] for name in ('CARGO', 'RUSTC', 'RUSTDOC')},
                         {'CARGO': '/toolchain/bin/cargo', 'RUSTC': '/toolchain/bin/rustc',
                          'RUSTDOC': '/toolchain/bin/rustdoc'})
        self.assertEqual((environment['RUSTFLAGS'], environment['CARGO_NET_OFFLINE']), ('-D warnings', 'true'))
        self.assertIn('RUSTFLAGS: -D warnings', self.workflow)
        self.assertEqual(environment['ANDROID_NDK_HOME'], '/sdk/ndk')
        # Cargo's runner calls adb by name.
        self.assertEqual(environment['PATH'].split(':')[0], '/sdk/platform-tools')
        # No debug information: the runner copies every test binary to the emulator.
        self.assertEqual(environment['CARGO_PROFILE_DEV_DEBUG'], '0')
        # The runner passes every MATHML_ setting on to the device: those of the workflow's step, and no other.
        hosted = {name: value.strip('"') for name, value in re.findall(r'^\s+(MATHML_\w+): (.+)$', self.workflow, re.M)}
        settings = {name: value for name, value in environment.items() if name.startswith('MATHML_')}
        self.assertEqual(sorted(settings), sorted(hosted))
        self.assertEqual(settings.pop('MATHML_FONT_DIRECTORY'), str(gate.FONTS))
        del hosted['MATHML_FONT_DIRECTORY']
        self.assertEqual(settings, hosted)
        self.assertEqual(len(settings['MATHML_REQUIRE_FONTS'].split()), 6)

    @mock.patch.dict(os.environ, {}, clear=True)
    def test_queue_worker_releases_the_emulator_with_its_own_owner_on_failure(self):
        lease = mock.Mock(returncode=0, stdout='{"avd":"MathMotif_Pixel_8_API_31_1","serial":"emulator-5554","port":5554}')
        with mock.patch.object(gate.subprocess, 'run', return_value=lease) as take, \
                mock.patch.object(gate, 'adb_text', side_effect=['31', 'arm64-v8a']), \
                mock.patch.object(gate, 'required') as release:
            with self.assertRaisesRegex(gate.Failed, 'instrumentation'), gate.android_emulator('adb', 31) as serial:
                self.assertEqual(serial, 'emulator-5554')
                raise gate.Failed('instrumentation')
        command = take.call_args.args[0]
        self.assertIn('--owner', command)
        self.assertTrue(command[command.index('--owner') + 1])
        self.assertEqual(release.call_args.args[0], command[:command.index('take')] +
                         ['release', '--serial', 'emulator-5554', '--outcome', 'incomplete'])

    def android(self, *results, fonts=None):
        """Run the Android step with gate.run giving `results` in turn, a prepared host and an emulator that
        boots; return what the step did, what ran in order, and what it printed."""
        events, pending = [], list(results)

        def run(command, *, timeout, env=None):
            events.append(([str(part) for part in command], env or {}))
            return pending.pop(0)

        @contextlib.contextmanager
        def emulator(adb, api):
            events.append(f'emulator-{api}')
            yield SERIAL if api == 35 else 'emulator-5582'

        with tempfile.TemporaryDirectory() as directory:
            scratch = Path(directory)
            (scratch / 'fonts').mkdir()
            for name in gate.TEST_ENVIRONMENT['MATHML_REQUIRE_FONTS'].split() if fonts is None else fonts:
                (scratch / 'fonts' / name).write_bytes(b'')
            sdk = (scratch, scratch / 'platform-tools/adb', scratch / 'emulator/emulator', scratch / 'ndk')
            printed = io.StringIO()
            with mock.patch.object(gate, 'run', side_effect=run), \
                    mock.patch.object(gate, 'sdk_paths', return_value=sdk), \
                    mock.patch.object(gate, 'pinned_gradle', return_value='gradle'), \
                    mock.patch.object(gate, 'rust_tool', side_effect=lambda name: f'/toolchain/bin/{name}'), \
                    mock.patch.object(gate, 'android_emulator', emulator), \
                    mock.patch.object(gate, 'android_count', side_effect=lambda folder, serial=None: 61 if serial else 6), \
                    mock.patch.object(gate, 'FONTS', scratch / 'fonts'), \
                    mock.patch.object(gate, 'CACHE', scratch / 'cache'), \
                    mock.patch.object(gate, 'ANDROID', scratch / 'android'), \
                    contextlib.redirect_stdout(printed):
                try:
                    result = gate.android_tests()
                except (gate.Failed, gate.Unmeasured) as error:
                    result = error
        return result, events, printed.getvalue()

    def test_the_tests_build_before_the_emulator_starts_and_run_on_it(self):
        result, events, printed = self.android((0, ''), (0, ''), (0, ''), (0, ''), (0, ''), (0, RUST_LOG), (0, ''), (0, ''))
        self.assertEqual(result, '474 Rust tests, 6 Android host tests and 122 Android instrumentation tests passed, none ignored or skipped')
        (panics, _), (host, on_host), (package, _), (check, _), (build, building), started, (tests, testing), (gradle, instrumenting), minimum, (old, on_minimum) = events
        # The host tests need no device, and the panic tests among them a library of their own.
        self.assertEqual(panics, [str(gate.PANIC_TESTS), 'kotlin'])
        self.assertEqual((host[0], host[-1]), ('gradle', 'testDebugUnitTest'))
        self.assertIn(f'-PmathMotifPanicLibrary={gate.PANICS}/jni', host)
        self.assertNotIn('ANDROID_SERIAL', on_host)
        self.assertEqual(package[0], str(gate.ROOT / 'scripts/build-android.sh'))
        # The library that is packaged has not their hook.
        self.assertEqual(check[1:], [str(gate.HOOK_CHECK), str(gate.ROOT / 'src/target/android/jni')])
        self.assertEqual(build, [str(part) for part in gate.rust_test_command('--no-run')])
        self.assertEqual((started, minimum), ('emulator-35', 'emulator-31'))
        self.assertEqual(old, gradle)
        self.assertEqual(on_minimum['ANDROID_SERIAL'], 'emulator-5582')
        self.assertEqual(tests[:2], [str(gate.ROOT / 'scripts/android-run.sh'), '--with-inputs'])
        self.assertEqual(tests[2:], [str(part) for part in gate.rust_test_command()])
        self.assertEqual(gradle[0], 'gradle')
        # adb reaches the gate's emulator alone, for Cargo's runner as for Gradle.
        self.assertNotIn('ANDROID_SERIAL', building)
        self.assertEqual(testing, {**building, 'ANDROID_SERIAL': SERIAL})
        self.assertEqual(instrumenting['ANDROID_SERIAL'], SERIAL)
        self.assertEqual((building['RUSTFLAGS'], building['RUSTDOC']), ('-D warnings', '/toolchain/bin/rustdoc'))
        # The gate's own line counts the package's tests; Queuekeeper reads the Rust tests from Cargo's lines.
        self.assertEqual(printed, 'Android API 35\nAndroid API 31\nExecuted 128 tests\n')
        self.assertEqual(counted(RUST_LOG + printed), (474 + 128, 0))

    def test_tests_that_do_not_build_for_android_fail_before_an_emulator_starts(self):
        result, events, _ = self.android((0, ''), (0, ''), (0, ''), (0, ''), (101, 'error: function `is_of_a_name` is never used\n'))
        self.assertIsInstance(result, gate.Failed)
        self.assertEqual(str(result), 'the Rust tests did not build for Android')
        self.assertEqual(len(events), 5)
        self.assertFalse(any(isinstance(event, str) for event in events))

    def test_host_tests_that_fail_stop_the_step_before_the_library_is_built(self):
        result, events, printed = self.android((0, ''), (1, 'ByteFormatTests > aLayoutIsReadAsItWasWritten FAILED\n'))
        self.assertIsInstance(result, gate.Failed)
        self.assertEqual(str(result), 'the Android host tests failed, or the public API differs from the recorded one')
        self.assertEqual((len(events), printed), (2, ''))

    def test_the_tests_must_pass_and_some_must_run(self):
        ignored = RUST_LOG.replace('4 passed; 0 failed; 0 ignored', '3 passed; 0 failed; 1 ignored')
        failed = RUST_LOG.replace('ok. 470 passed; 0 failed', 'FAILED. 469 passed; 1 failed')
        none = 'test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n'
        for (status, log), message in (((101, failed), '1 of 474 tests failed'),
                                       ((101, 'error: test failed, to rerun pass `--test layout`\n'), 'exited 101'),
                                       ((0, ignored), '473 tests passed, 1 ignored (at least 1 must pass)'),
                                       ((0, none), '0 tests passed, 0 ignored (at least 1 must pass)'),
                                       ((0, ''), '0 tests passed, 0 ignored (at least 1 must pass)')):
            with self.subTest(message=message):
                result, events, printed = self.android((0, ''), (0, ''), (0, ''), (0, ''), (0, ''), (status, log))
                self.assertIsInstance(result, gate.Failed)
                self.assertEqual(str(result), f'Rust tests: {message}')
                # The package's tests do not run, and the gate counts none.
                self.assertEqual([event if isinstance(event, str) else Path(event[0][0]).name for event in events],
                                 ['build-panic-tests.sh', 'gradle', 'build-android.sh', Path(sys.executable).name, 'android-cargo.sh',
                                  'emulator-35', 'android-run.sh'])
                self.assertEqual(printed, 'Android API 35\n')

    def test_a_missing_required_font_leaves_the_step_unmeasured(self):
        required = gate.TEST_ENVIRONMENT['MATHML_REQUIRE_FONTS'].split()
        for missing in required:
            with self.subTest(missing=missing):
                result, events, _ = self.android(fonts=[name for name in required if name != missing])
                self.assertIsInstance(result, gate.Unmeasured)
                self.assertIn('scripts/fetch-test-fonts.sh src/target/test-fonts', str(result))
                self.assertEqual(events, [])
