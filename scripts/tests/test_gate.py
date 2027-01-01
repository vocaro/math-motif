"""The release gate's judgments, without running a suite."""
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import gate  # noqa: E402
sys.path.insert(0, str(gate.ROOT / "tools/rust"))
import mathml_core  # noqa: E402
from queuekeeper import config as queue_config  # noqa: E402
from queuekeeper_apple.simulators.matrix import BundleResults  # noqa: E402


def xctest_log(executed, failures=0, skipped=0, outcome="passed"):
    skips = f"with {skipped} test{'s' if skipped != 1 else ''} skipped and " if skipped else "with "
    return (f"Test Suite 'MathMotifTests.xctest' {outcome} at 2026-10-23 12:00:00.000.\n"
            f"\t Executed {executed} tests, {skips}{failures} failures (0 unexpected) in 1.0 (1.0) seconds\n"
            f"Test Suite 'All tests' {outcome} at 2026-10-23 12:00:00.001.\n"
            f"\t Executed {executed} tests, {skips}{failures} failures (0 unexpected) in 1.0 (1.0) seconds\n")


def swift_testing_log(executed, issues=0):
    if issues:
        return (f"\u2718 Test run with {executed} tests in 69 suites failed after 9.1 seconds "
                f"with {issues} issue{'s' if issues != 1 else ''}.\n")
    return f"\u2714 Test run with {executed} tests in 69 suites passed after 9.1 seconds.\n"


class SuiteJudgmentTests(unittest.TestCase):
    def test_a_full_suite_with_nothing_skipped_passes(self):
        self.assertEqual(gate.swift_tests(0, xctest_log(814)), "814 tests passed, none skipped")

    def test_missing_w3c_measurements_reach_the_gate_summary(self):
        notice = "W3C MathML test suite (presentation) not fetched at /cache: no formula was measured"
        self.assertIn(notice, gate.swift_tests(0, notice + "\n" + xctest_log(814)))

    def test_a_failed_test_fails_the_suite(self):
        with self.assertRaisesRegex(gate.Failed, "1 of 814 tests failed"):
            gate.swift_tests(1, xctest_log(814, failures=1, outcome="failed"))

    def test_a_skipped_test_fails_the_suite(self):
        with self.assertRaisesRegex(gate.Failed, "1 of 814 tests skipped"):
            gate.swift_tests(0, xctest_log(814, skipped=1))

    def test_a_suite_that_ran_no_tests_fails(self):
        with self.assertRaisesRegex(gate.Failed, "ran no tests"):
            gate.swift_tests(0, xctest_log(0))

    def test_a_build_failure_fails_and_a_silent_success_is_unmeasured(self):
        with self.assertRaisesRegex(gate.Failed, "exited 1 before reporting any test totals"):
            gate.swift_tests(1, "error: compile command failed\n")
        with self.assertRaises(gate.Unmeasured):
            gate.swift_tests(0, "Build complete!\n")

    def test_swift_testing_runs_count_beside_xctest(self):
        self.assertEqual(gate.swift_tests(0, xctest_log(0) + swift_testing_log(814)), "814 tests passed, none skipped")
        self.assertEqual(gate.swift_tests(0, xctest_log(14) + swift_testing_log(800)), "814 tests passed, none skipped")
        with self.assertRaisesRegex(gate.Failed, "ran no tests"):
            gate.swift_tests(0, xctest_log(0) + swift_testing_log(0))

    def test_a_swift_testing_failure_fails_the_suite(self):
        with self.assertRaisesRegex(gate.Failed, "2 of 814 tests failed"):
            gate.swift_tests(1, xctest_log(0) + swift_testing_log(814, issues=2))

    def test_a_canceled_swift_testing_test_counts_as_skipped(self):
        log = '\U0010028c Test "testMeasureWorkerDepth" was cancelled after 0.001 seconds: "Set it"\n' + swift_testing_log(814)
        with self.assertRaisesRegex(gate.Failed, "1 of 814 tests skipped"):
            gate.swift_tests(0, log)

    def test_counts_from_a_result_bundle_replace_the_log(self):
        self.assertEqual(gate.swift_tests(0, "** TEST SUCCEEDED **\n", counts=(814, 0)), "814 tests passed, none skipped")
        with self.assertRaisesRegex(gate.Failed, "1 of 814 tests skipped"):
            gate.swift_tests(0, "** TEST SUCCEEDED **\n", counts=(814, 1))

    def test_unittest_summaries(self):
        self.assertEqual(gate.unittest_result(0, "Ran 12 tests in 3.1s\n\nOK\n"), "12 tests passed, none skipped")
        with self.assertRaisesRegex(gate.Failed, "2 of 12 tests skipped"):
            gate.unittest_result(0, "Ran 12 tests in 3.1s\n\nOK (skipped=2)\n")
        with self.assertRaisesRegex(gate.Failed, "failures=1"):
            gate.unittest_result(1, "Ran 12 tests in 3.1s\n\nFAILED (failures=1)\n")
        with self.assertRaisesRegex(gate.Failed, "ran no tests"):
            gate.unittest_result(0, "Ran 0 tests in 0.0s\n\nOK\n")


class PathCaseTests(unittest.TestCase):
    def test_paths_or_directories_that_differ_only_in_case_clash(self):
        self.assertEqual(gate.case_clashes(["Tools/BidiText/generate_font.py", "tools/speechreview/generate.py"]),
                         [["Tools", "tools"]])
        self.assertEqual(gate.case_clashes(["doc/README.md", "doc/Readme.md", "doc/user-guide.md"]),
                         [["doc/README.md", "doc/Readme.md"]])
        self.assertEqual(gate.case_clashes(["tools/biditext/generate_font.py", "tools/speechreview/generate.py",
                                            "tests/apple/BidiTextTests.swift"]), [])

    def test_a_clash_in_the_index_fails_the_check(self):
        listing = subprocess.CompletedProcess([], 0, stdout=b"Tools/BidiText/generate_font.py\0tools/speechreview/generate.py\0")
        with mock.patch.object(gate.subprocess, "run", return_value=listing):
            with self.assertRaisesRegex(gate.Failed, "differ only in letter case: Tools and tools$"):
                gate.path_case()


def tracked(*patterns):
    listing = subprocess.run(["git", "ls-files", "-z", *patterns], cwd=gate.ROOT, capture_output=True, check=True,
                             timeout=60).stdout.decode()
    return [path for path in listing.split("\0") if path]


class CoverageTests(unittest.TestCase):
    """What the tests read and where they are, against what a landing runs."""

    # A string that is a path under doc/, from the root or relative: "doc/a.md", "../../../doc/a.md", 'doc/a/*'.
    # Or the name of a document of the root, alone or relative: "README.md", "../../README.md".
    DOCUMENT = re.compile(r"""["'](?:\.\./)*(doc/[^"'\s#]+|[A-Z]+\.md)["']""")

    def documents_read(self, sources, documents):
        """Each document that a string in the sources names, itself or by its directory, with the sources."""
        found = {}
        for source, text in sources.items():
            for name in self.DOCUMENT.findall(text):
                folder = name.rstrip("*").rstrip("/") + "/"
                for document in documents:
                    if document == name or document.startswith(folder):
                        found.setdefault(document, set()).add(source)
        return found

    def test_a_document_is_found_by_its_path_or_its_directory(self):
        documents = ["doc/a.md", "doc/b/c.md", "doc/b/d.md", "doc/e.md", "README.md", "CHANGELOG.md"]
        sources = {"x.rs": 'include_str!("../../doc/a.md"); // see doc/e.md#part', "y.py": "ROOT / 'doc/b'",
                   "z.csproj": '<None Include="../doc/b/*" />', "w.py": '"doc/missing.md"',
                   "v.swift": 'appendingPathComponent("../../README.md") // not CHANGELOG.md',
                   "u.py": "archive.read('font/README.md')"}
        self.assertEqual(self.documents_read(sources, documents),
                         {"doc/a.md": {"x.rs"}, "doc/b/c.md": {"y.py", "z.csproj"}, "doc/b/d.md": {"y.py", "z.csproj"},
                          "README.md": {"v.swift"}})

    def test_a_document_that_code_reads_takes_the_code_gate(self):
        """A landing of documents alone skips the gate, so queue.unread.exclude names each one that a test
        or a build reads. This finds the ones that a string in the sources names in one piece."""
        config = queue_config.load(gate.ROOT)
        paths = tracked("*.rs", "*.py", "*.sh", "*.swift", "*.kt", "*.kts", "*.cs", "*.csproj", "*.cpp", "*.hpp",
                        "*.txt", "*.toml", ":!doc/")
        sources = {path: (gate.ROOT / path).read_text(encoding="utf-8", errors="replace") for path in paths}
        found = self.documents_read(sources, tracked("doc/", ":(glob)*.md"))
        self.assertIn("src/core/tests/attribute_pairs.rs", found["doc/supported-attributes.md"])
        self.assertIn("doc/licenses/THIRD_PARTY_NOTICES.md", found)
        self.assertIn("tests/apple/ReadmeExample.swift", found["README.md"])
        self.assertIn("scripts/release.py", found["CHANGELOG.md"])
        self.assertEqual({path: sorted(readers) for path, readers in found.items()
                          if queue_config.unread(config, path)}, {})
        # An entry that names no document protects nothing.
        for key in config["queue"]["unread"]["exclude"]:
            self.assertTrue(tracked(key), key)

    def test_every_python_test_module_is_in_a_folder_that_a_step_discovers(self):
        discovered = []
        def run(command, **_):
            if "discover" in command:
                options = dict(zip(command, command[1:]))
                discovered.append((gate.ROOT / options["-s"], options.get("-p", "test*.py")))
            return 0, "Ran 13 tests in 1.0s\n\nOK\n"
        with mock.patch.object(gate, "run", side_effect=run), \
                mock.patch.object(gate, "inspected", return_value=Path("/nonexistent/python")), \
                mock.patch.object(gate.subprocess, "run", return_value=mock.Mock(stdout="/nonexistent/bin\n")):
            gate.own_tests()
            gate.tool_tests()
        modules = [gate.ROOT / path for path in tracked("*.py") if Path(path).name.startswith("test_")]
        self.assertTrue(modules)
        self.assertEqual([str(module) for module in modules
                          if not any(module.parent == folder and module.match(pattern) for folder, pattern in discovered)], [])

    def test_no_test_that_the_gate_discovers_starts_a_browser(self):
        # browser_reference_test.py drives the reference adapter's browser, on request: the gate's
        # discovery does not match its name, so setup downloads no browser.
        adapter = gate.VALIDATION / "references.cjs"
        self.assertTrue(adapter.is_file())
        for path in tracked("tools/externalvalidation/test_*.py"):
            self.assertNotIn(adapter.name, (gate.ROOT / path).read_text(), path)
        self.assertIn(adapter.name, (gate.VALIDATION / "browser_reference_test.py").read_text())

    def test_the_gate_requires_the_fonts_that_the_hosted_workflows_do(self):
        for name in ("android", "linux", "windows"):
            with self.subTest(workflow=name):
                source = (gate.ROOT / f".github/workflows/{name}.yml").read_text()
                self.assertEqual(re.findall(r"MATHML_REQUIRE_FONTS: (.+)", source),
                                 [gate.TEST_ENVIRONMENT["MATHML_REQUIRE_FONTS"]])


class PrerequisiteTests(unittest.TestCase):
    def test_the_tool_tests_need_no_node_and_are_given_no_browser(self):
        environments = []
        def run(command, env=None, **_):
            environments.append(env or {})
            return 0, "Ran 13 tests in 1.0s\n\nOK\n"
        with mock.patch.object(gate.shutil, "which", return_value=None), \
                mock.patch.object(gate, "run", side_effect=run), \
                mock.patch.object(gate, "inspected", return_value=Path("/nonexistent/python")), \
                mock.patch.object(gate.subprocess, "run", return_value=mock.Mock(stdout="/nonexistent/bin\n")):
            self.assertEqual(gate.tool_tests(), "13 tests passed, none skipped")
        self.assertEqual(environments[-1], {"MATHML_NATIVE_RENDERER": "/nonexistent/bin/MathMLExternalRender"})

    def test_a_missing_environment_or_source_cache_is_unmeasured(self):
        with mock.patch.object(gate, "CORPUS", Path("/nonexistent/corpus-venv")):
            with self.assertRaisesRegex(gate.Unmeasured, "no Python environment"):
                gate.corpus()


class SetupTests(unittest.TestCase):
    """Setup is the provision lane that runs before every other lane: it fills gaps only."""

    # Setup's last step: the fonts that the Rust tests read and macOS lacks.
    TEST_FONTS = [str(gate.ROOT / "scripts/fetch-test-fonts.sh"), str(gate.ROOT / "src/target/test-fonts")]
    # The step that fetches the MathML Core tables the generators in tools/rust read.
    TABLES = [sys.executable, str(gate.ROOT / "tools/rust/mathml_core.py"), "fetch"]

    def test_the_pinned_tables_are_kept_in_the_gates_cache_by_revision(self):
        self.assertEqual(mathml_core.cache(), gate.CACHE / "mathml-core" / mathml_core.pins()["revision"])

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.cache = Path(directory.name) / "gate"
        self.sources = [(self.cache / "corpus-sources/set/a.cnxml", hashlib.sha256(b"a").hexdigest()),
                        (self.cache / "corpus-sources/set/LICENSE", hashlib.sha256(b"license").hexdigest())]

    def prepared(self):
        for environment in (gate.TOOLS.name, gate.CORPUS.name):
            (self.cache / environment / "bin").mkdir(parents=True)
            (self.cache / environment / "bin/python").touch()
        for (path, _), content in zip(self.sources, (b"a", b"license")):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)

    def setup(self, failing=None, which=lambda name: name):
        """Run gate.setup with its commands recorded, not run; the command starting with failing exits 1.
        Return its status, the first three parts of each command, the commands whole and the output."""
        commands, locked = [], []
        def run(command, **_):
            commands.append([str(part) for part in command])
            with open(self.cache / "setup.lock") as other:
                try:
                    gate.fcntl.flock(other, gate.fcntl.LOCK_EX | gate.fcntl.LOCK_NB)
                except BlockingIOError:
                    locked.append(True)
            return mock.Mock(returncode=1 if failing and commands[-1][:len(failing)] == failing else 0)
        output = io.StringIO()
        with mock.patch.object(gate, "CACHE", self.cache), \
                mock.patch.object(gate, "TOOLS", self.cache / gate.TOOLS.name), \
                mock.patch.object(gate, "CORPUS", self.cache / gate.CORPUS.name), \
                mock.patch.object(gate, "SOURCES", self.cache / "corpus-sources"), \
                mock.patch.object(gate, "pinned_sources", return_value=self.sources), \
                mock.patch.object(gate, "inspected"), \
                mock.patch.object(gate.shutil, "which", side_effect=which), \
                mock.patch.object(gate.subprocess, "run", side_effect=run), contextlib.redirect_stdout(output):
            status = gate.setup()
        self.assertEqual(locked, [True] * len(commands), "every step runs under the setup lock")
        return status, [command[:3] for command in commands], commands, output.getvalue()

    def test_pinned_downloads_use_the_homebrew_ca_bundle_on_a_mac_without_an_override(self):
        bundle = self.cache / "cert.pem"
        bundle.parent.mkdir()
        with mock.patch.object(gate, "BREW_CA", bundle), mock.patch.object(sys, "platform", "darwin"), \
                mock.patch.dict(os.environ, {}, clear=True), mock.patch.object(gate.subprocess, "run", return_value=mock.Mock(returncode=0)) as run:
            gate.prepare(["python", "fetch"], pinned_download=True)
            self.assertIsNone(run.call_args.kwargs.get("env"))
            bundle.touch()
            gate.prepare(["python", "fetch"], pinned_download=True)
            self.assertEqual(run.call_args.kwargs["env"]["SSL_CERT_FILE"], str(bundle))
            self.assertNotIn("SSL_CERT_FILE", os.environ)
            gate.prepare(["uv", "venv"])
            self.assertIsNone(run.call_args.kwargs.get("env"))
            for key in ("SSL_CERT_FILE", "SSL_CERT_DIR"):
                with mock.patch.dict(os.environ, {key: "custom"}):
                    gate.prepare(["python", "fetch"], pinned_download=True)
                    self.assertIsNone(run.call_args.kwargs.get("env"))

    def test_the_provision_lane_runs_setup(self):
        lanes = json.loads((gate.ROOT / "queuekeeper.json").read_text())["lanes"]
        self.assertEqual(lanes["provision"],
                         {"command": ["python3", "scripts/gate.py", "--setup"], "resource": "light", "timeout": 40})

    def test_a_prepared_machine_only_checks_its_pins(self):
        self.prepared()
        status, commands, _, _ = self.setup()
        self.assertEqual(status, 0)
        self.assertEqual(commands, [["uv", "pip", "install"], ["uv", "pip", "install"], self.TABLES,
                                    [str(gate.RUST_CORE), "--setup"], self.TEST_FONTS])

    def test_a_new_machine_gets_both_environments_and_the_missing_sources(self):
        status, commands, full_commands, _ = self.setup()
        self.assertEqual(status, 0)
        self.assertEqual(commands, [["uv", "venv", "--python"], ["uv", "pip", "install"],
                                    ["uv", "venv", "--python"], ["uv", "pip", "install"],
                                    [str(self.cache / "corpus-venv/bin/python"), str(gate.VALIDATION / "bundle_corpora.py"),
                                     "--cache"], self.TABLES,
                                    [str(gate.RUST_CORE), "--setup"], self.TEST_FONTS])
        self.assertEqual(full_commands[0][3:], ["3.14", "--allow-existing", str(self.cache / "tools-venv-py314")])
        self.assertEqual(full_commands[2][3:], ["3.12", "--allow-existing", str(self.cache / "corpus-venv")])

    def test_the_bundler_fetches_into_the_cache_and_writes_its_regeneration_outside_the_checkout(self):
        self.prepared()
        self.sources[0][0].unlink()
        status, _, commands, _ = self.setup()
        self.assertEqual(status, 0)
        bundler = next(command for command in commands if command[1].endswith("bundle_corpora.py"))
        self.assertEqual(bundler[2:5], ["--cache", str(self.cache / "corpus-sources"), "--download"])
        self.assertNotIn("--verify", bundler)
        output = Path(bundler[bundler.index("--output") + 1])
        self.assertFalse(output.is_relative_to(gate.ROOT), output)

    def test_a_drifted_source_stops_setup_and_is_kept(self):
        self.prepared()
        self.sources[1][0].write_bytes(b"changed")
        status, commands, _, output = self.setup()
        self.assertEqual(status, 1)
        self.assertIn("1 corpus sources differ from their pins", output)
        self.assertEqual(self.sources[1][0].read_bytes(), b"changed")
        self.assertNotIn(self.TABLES, commands)

    def test_a_failed_step_stops_setup_and_names_it(self):
        self.prepared()
        status, commands, _, output = self.setup(failing=self.TABLES)
        self.assertEqual(status, 1)
        self.assertEqual(commands[-1], self.TABLES)
        self.assertIn(f"Setup stopped: `{' '.join(self.TABLES)}` exited 1", output)

    def test_missing_uv_or_rustup_stops_setup(self):
        self.prepared()
        status, _, _, output = self.setup(which=lambda name: None if name == "rustup" else name)
        self.assertEqual(status, 3)
        self.assertIn("Install rustup", output)
        status, commands, _, _ = self.setup(which=lambda name: None)
        self.assertEqual((status, commands), (2, []))

    def test_setup_needs_neither_node_nor_a_browser(self):
        self.prepared()
        status, _, commands, _ = self.setup(which=lambda name: None if name in ("node", "pnpm") else name)
        self.assertEqual(status, 0)
        self.assertEqual([command for command in commands if {"pnpm", "playwright", "node"} & set(command)], [])


class ParallelismTests(unittest.TestCase):
    """Admission counts the gate as one job, so it bounds what it starts."""

    def commands(self, step):
        commands = []
        def run(command, **_):
            commands.append([str(part) for part in command])
            if "--test-ios-limits" in commands[-1]:
                return 0, "test result: ok. 2 passed; 0 failed; 0 ignored;"
            return 0, "Ran 13 tests in 1.0s\n\nOK\n" if "unittest" in commands[-1] else xctest_log(814)
        runtime = {"version": "27.0", "buildversion": "24A1", "identifier": "runtime"}
        device = mock.Mock(udid="UDID")
        with mock.patch.object(gate, "run", side_effect=run), \
                mock.patch.object(gate, "BUILD", Path("/nonexistent/gate")), \
                mock.patch.object(gate, "simulator_identities", return_value=(runtime, {"identifier": "type"})), \
                mock.patch.object(gate, "verify_runtime"), \
                mock.patch.object(gate.pool, "member", return_value=contextlib.nullcontext(device)), \
                mock.patch.object(gate, "inspected", return_value=Path("/nonexistent/python")), \
                mock.patch.object(gate.subprocess, "run", return_value=mock.Mock(stdout="/nonexistent/bin\n")), \
                contextlib.redirect_stdout(io.StringIO()):
            step()
        return commands

    def test_every_build_takes_two_jobs_and_tests_run_in_one_process(self):
        steps = dict(step for steps in gate.SUITES.values() for step in steps)
        commands = [command for name in ("macOS debug", "macOS optimized", "iOS simulator", "validation tools")
                    for command in self.commands(steps[name]) if command[0] in ("swift", "xcodebuild")]
        self.assertEqual([command[:2] for command in commands],
                         [["swift", "test"], ["swift", "test"], ["xcodebuild", "test"], ["swift", "build"]])
        for command in commands:
            flag = "-jobs" if command[0] == "xcodebuild" else "--jobs"
            self.assertIn(flag, command, command)
            self.assertEqual(command[command.index(flag) + 1], "2", command)
        self.assertNotIn("--parallel", commands[0] + commands[1])
        # Swift Testing runs a suite's tests concurrently unless told not to; the gate's width holds one.
        self.assertIn("--no-parallel", commands[0])
        self.assertIn("--no-parallel", commands[1])
        self.assertEqual(commands[2][commands[2].index("-parallel-testing-enabled") + 1], "NO")
        # Each iOS test has XCTest's own time limit, so that a hung test fails by itself, named.
        self.assertEqual(commands[2][commands[2].index("-test-timeouts-enabled") + 1], "YES")
        self.assertEqual(commands[2][commands[2].index("-default-test-execution-time-allowance") + 1], "600")


class RustCoreTests(unittest.TestCase):
    """The Rust core's own tests, and its build, which every suite of the package needs first."""

    def core(self, step, *results, rustup="rustup"):
        """Run `step` with gate.run giving `results` in turn; return what it did and its calls."""
        calls, pending = [], list(results)
        def run(command, **options):
            calls.append(([str(part) for part in command], options["env"]))
            return pending.pop(0)
        with mock.patch.object(gate, "run", side_effect=run), mock.patch.object(gate.shutil, "which", return_value=rustup):
            try:
                return step(), calls
            except (gate.Failed, gate.Unmeasured) as error:
                return error, calls

    def test_every_suite_builds_the_same_core_first(self):
        result, calls = self.core(lambda: gate.swift_suite("debug", "-c", "debug"), (0, ""), (0, swift_testing_log(818)))
        self.assertEqual(result, "818 tests passed, none skipped")
        (build, build_environment), (suite, _) = calls
        self.assertEqual(build, [str(gate.RUST_CORE), "macos", "ios-simulator"])
        self.assertEqual(build_environment, {"CARGO_BUILD_JOBS": "2", "CARGO_NET_OFFLINE": "true",
                                             "RUSTFLAGS": "-D warnings", **gate.TEST_ENVIRONMENT})
        self.assertEqual(suite[:5], ["swift", "test", "--jobs", "2", "--no-parallel"])

    def test_a_core_that_does_not_build_fails_and_runs_no_suite(self):
        result, calls = self.core(lambda: gate.swift_suite("debug"), (101, "error[E0308]: mismatched types"))
        self.assertIsInstance(result, gate.Failed)
        self.assertEqual(len(calls), 1)

    def test_a_missing_toolchain_or_crate_is_unmeasured(self):
        for output in ("error: toolchain '1.95.0-aarch64-apple-darwin' is not installed",
                       "attempting to make an HTTP request, but --offline was specified"):
            self.assertIsInstance(self.core(lambda: gate.swift_suite("debug"), (1, output))[0], gate.Unmeasured, output)
        result, calls = self.core(gate.rust_tests, rustup=None)
        self.assertIsInstance(result, gate.Unmeasured)
        self.assertEqual(calls, [])

    def test_the_cores_own_tests_are_counted_over_every_binary(self):
        def log(*runs):
            return "".join(f"test result: {'FAILED' if failed else 'ok'}. {passed} passed; {failed} failed; {ignored} ignored; "
                           "0 measured; 0 filtered out; finished in 0.10s\n" for passed, failed, ignored in runs)
        result, calls = self.core(gate.rust_tests, (0, log((20, 0, 0), (0, 0, 0), (9, 0, 0))),
                                  (0, log((15, 0, 0))), (0, log((1, 0, 0))), (0, log((1, 0, 0))))
        self.assertEqual(result, "46 tests passed, none ignored")
        self.assertEqual([command[-1] for command, _ in calls],
                         ["--test", "--test-package", "--test-mathml-only", "--test-latex-only"])
        self.assertTrue(all(environment["CARGO_NET_OFFLINE"] == "true" for _, environment in calls))
        for status, output in ((101, log((20, 0, 0), (8, 1, 0))), (0, log((20, 0, 1))), (0, log((0, 0, 0))), (101, "")):
            self.assertIsInstance(self.core(gate.rust_tests, (status, output))[0], gate.Failed, output)
            self.assertIsInstance(self.core(gate.rust_tests, (0, log((29, 0, 0))), (status, output))[0], gate.Failed, output)
            # A crate that does not package, or whose packaged tests miss a file, fails the suite as well.
            result, calls = self.core(gate.rust_tests, (0, log((29, 0, 0))), (status, output))
            self.assertIsInstance(result, gate.Failed, output)
            self.assertEqual(calls[-1][0], [str(gate.RUST_CORE), "--test-package"])

    def test_ios_stack_tests_must_both_pass(self):
        step = lambda: gate.ios_rust_tests(mock.Mock(udid="UDID"))
        for status, output in ((101, "test result: FAILED. 1 passed; 1 failed; 0 ignored;"),
                               (0, "test result: ok. 1 passed; 0 failed; 0 ignored;"),
                               (0, "test result: ok. 2 passed; 0 failed; 1 ignored;"),
                               (0, "")):
            result, calls = self.core(step, (status, output))
            self.assertIsInstance(result, gate.Failed, output)
            self.assertEqual(calls[0][0], [str(gate.RUST_CORE), "--test-ios-limits", "UDID"])


class SideBySideTests(unittest.TestCase):
    """The suites run side by side as queuekeeper.json's gate-suites group, each lane with its own
    log and outcome, inside the gate's admission."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.build = Path(directory.name)
        for name, value in (("RESULTS", self.build / "results"), ("LANES", self.build / "lanes")):
            patch = mock.patch.object(gate, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def group(self, status=0, written=None, logs=None, serial=False):
        """Run gate.suites with `qk run` replaced: it writes each lane's log and the results given."""
        calls = []
        def run(command, **options):
            calls.append(([str(part) for part in command], options))
            gate.LANES.mkdir(parents=True, exist_ok=True)
            gate.RESULTS.mkdir(parents=True, exist_ok=True)
            for name, text in (logs or {}).items():
                (gate.LANES / f"gate-{name}.log").write_text(text)
            for name, results in (written or {}).items():
                (gate.RESULTS / f"{name}.json").write_text(json.dumps(results))
            return status, ""
        output = io.StringIO()
        with mock.patch.object(gate, "run", side_effect=run), contextlib.redirect_stdout(output):
            results = gate.suites(serial)
        return results, calls, output.getvalue()

    def passed(self):
        return {name: [[step, "passed", "814 tests passed, none skipped"] for step, _ in steps]
                for name, steps in gate.SUITES.items()}

    def test_each_suite_is_a_lane_of_the_group_and_all_run_at_once(self):
        TIMEOUTS = {"macos-debug": 2400, "macos-optimized": 2100, "rust-core": 2100, "ios": 3000, "corpus": 310}
        lanes = json.loads((gate.ROOT / "queuekeeper.json").read_text())["lanes"]
        self.assertEqual(lanes[gate.GROUP]["parallel"], [f"gate-{name}" for name in gate.SUITES])
        self.assertEqual(list(gate.SUITES), ["macos-debug", "macos-optimized", "rust-core", "ios", "corpus"])
        self.assertEqual(lanes[gate.GROUP]["jobs"], 5)
        # Every suite, the group and the gate are heavy lanes that qk may send to another machine,
        # the iOS suite to a member of the simulator pool there; none says "here" or carries a
        # "buildHost" mark. The provision lane prepares what the debug suite's tools and the corpus
        # read in that machine's checkout.
        for name in gate.SUITES:
            command = ["python3", "scripts/gate.py", "--suite", name]
            if name == "ios":
                command = ["env", "MATHML_GATE_IOS_RUNTIME=com.apple.CoreSimulator.SimRuntime.iOS-27-2",
                           "MATHML_GATE_IOS_BUILD=24B8117", *command]
            # Each lane's timeout is its hang backstop, chosen in doc/developer-guide.md#gate-bounds from measured runs.
            self.assertEqual(lanes[f"gate-{name}"],
                             {"command": command, "resource": "heavy", "timeout": TIMEOUTS[name]})
        # The iOS lane's backstop leaves a hung test its own allowance first.
        self.assertGreater(TIMEOUTS["ios"], int(gate.TEST_ALLOWANCE[-1]))
        for name in [gate.GROUP, "gate", "gate-queued"]:
            self.assertEqual(lanes[name]["resource"], "heavy", name)
            self.assertNotIn("buildHost", lanes[name], name)
            self.assertNotIn("here", lanes[name], name)
        self.assertIn("provision", lanes)
        # The checks alone are a lane too, for every path: scripts/tests/test_lanes.py holds the lanes' inputs.
        self.assertEqual(lanes["gate-checks"], {"command": ["python3", "scripts/gate.py", "--checks"],
                                                "resource": "light", "timeout": 60, "inputs": ["**"]})
        # The validation tools build in the debug suite's path, so they follow it in its lane.
        self.assertEqual([step for step, _ in gate.SUITES["macos-debug"]],
                         ["macOS debug", "Swift panic tests", "validation tools", "Swift public API"])

    def test_the_group_runs_inside_the_gates_admission_and_serial_runs_one_lane_at_a_time(self):
        with tempfile.TemporaryFile() as lock:
            token = json.dumps({"schemaVersion": 1, "locks": [{"fd": lock.fileno(), "path": "slot"},
                                                              {"fd": 9999, "path": "closed"}]})
            with mock.patch.dict(os.environ, {"QUEUEKEEPER_RESOURCE_TOKEN": token}):
                os.environ.pop("QUEUEKEEPER_ROOT", None)
                _, calls, _ = self.group(written=self.passed())
                _, serial, _ = self.group(written=self.passed(), serial=True)
            self.assertEqual(calls[0][1]["pass_fds"], (lock.fileno(),))
        # The group is heavy, which could send it to another machine, so the nested run says --here and
        # its lanes run where the gate runs, admission or not.
        # The project keeps no launcher copy: the installed qk runs it outside the queue.
        self.assertEqual(calls[0][0], ["qk", "run", "--here", "gate-suites"])
        self.assertEqual(serial[0][0], ["qk", "run", "--here", "--serial", "gate-suites"])
        with mock.patch.dict(os.environ, {"QUEUEKEEPER_RESOURCE_TOKEN": ""}):
            self.assertEqual(gate.admission(), ())

    def test_the_group_runs_with_the_queuekeeper_revision_the_worker_selected(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "bin").mkdir()
            (Path(folder) / "bin/qk").write_text("")
            with mock.patch.dict(os.environ, {"QUEUEKEEPER_ROOT": folder}):
                self.assertEqual(gate.queuekeeper(), [sys.executable, str((Path(folder) / "bin/qk").resolve())])
            # A root without Queuekeeper's command falls back to the installed one.
            with mock.patch.dict(os.environ, {"QUEUEKEEPER_ROOT": str(Path(folder) / "missing")}):
                self.assertEqual(gate.queuekeeper(), ["qk"])

    def test_each_step_keeps_its_lanes_result_and_each_log_prints_once(self):
        written = self.passed()
        written["ios"] = [["iOS simulator", "failed", "1 of 814 tests failed"]]
        logs = {name: f"Test Suite 'All tests' passed at now.\n\t Executed 814 tests, from {name}\n"
                for name in gate.SUITES}
        results, _, output = self.group(status=1, written=written, logs=logs)
        self.assertEqual([(step, outcome) for step, outcome, _ in results],
                         [("macOS debug", "passed"), ("Swift panic tests", "passed"), ("validation tools", "passed"),
                          ("Swift public API", "passed"),
                          ("macOS optimized", "passed"), ("Rust core tests", "passed"), ("Rust public API", "passed"),
                          ("iOS simulator", "failed"), ("bundled corpus", "passed")])
        for name in gate.SUITES:
            self.assertEqual(output.count(f"from {name}\n"), 1, name)

    def test_a_lane_that_wrote_no_result_leaves_its_steps_unmeasured_and_an_old_result_is_not_read(self):
        gate.RESULTS.mkdir(parents=True)
        (gate.RESULTS / "ios.json").write_text(json.dumps([["iOS simulator", "passed", "from an earlier run"]]))
        written = self.passed()
        del written["ios"], written["macos-debug"]
        results, _, _ = self.group(status=3, written=written)
        self.assertEqual([(step, outcome) for step, outcome, _ in results],
                         [("macOS debug", "unmeasured"), ("Swift panic tests", "unmeasured"), ("validation tools", "unmeasured"),
                          ("Swift public API", "unmeasured"),
                          ("macOS optimized", "passed"), ("Rust core tests", "passed"), ("Rust public API", "passed"),
                          ("iOS simulator", "unmeasured"), ("bundled corpus", "passed")])
        self.assertIn("gate-ios, wrote no result", results[7][2])

    def test_a_group_outcome_its_lanes_results_do_not_show_is_kept(self):
        results, _, _ = self.group(status=1, written=self.passed())
        self.assertEqual(results[-1][:2], ("gate-suites", "failed"))
        results, _, _ = self.group(status=2, written=self.passed())
        self.assertEqual(results[-1], ("gate-suites", "unmeasured", "`qk run gate-suites` exited 2"))
        results, _, _ = self.group(status=0, written=self.passed())
        self.assertEqual(gate.status(results), 0)

    def test_a_group_past_its_hang_bound_leaves_every_step_unmeasured(self):
        def hung(command, **_):
            raise gate.Unmeasured("`python3` gave no result within 14400 s")
        with mock.patch.object(gate, "run", side_effect=hung), contextlib.redirect_stdout(io.StringIO()):
            results = gate.suites()
        self.assertEqual({outcome for _, outcome, _ in results}, {"unmeasured"})
        self.assertEqual(len(results), 9)
        self.assertIn("within 14400 s", results[0][2])

    def test_a_suite_lane_runs_its_steps_in_turn_and_writes_their_results(self):
        ran = []
        suites = {"macos-debug": [("macOS debug", lambda: ran.append("debug") or "814 tests passed, none skipped"),
                                  ("validation tools", lambda: ran.append("tools") or "13 tests passed, none skipped")],
                  "ios": [("iOS simulator", mock.Mock(side_effect=gate.Unmeasured("no runtime")))]}
        with mock.patch.object(gate, "SUITES", suites), mock.patch.object(gate, "head", return_value="commit"), \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(gate.suite("macos-debug"), 0)
            self.assertEqual(gate.suite("ios"), 3)
        self.assertEqual(ran, ["debug", "tools"])
        self.assertEqual(json.loads((gate.RESULTS / "macos-debug.json").read_text()),
                         [["macOS debug", "passed", "814 tests passed, none skipped"],
                          ["validation tools", "passed", "13 tests passed, none skipped"]])
        self.assertEqual(json.loads((gate.RESULTS / "ios.json").read_text()),
                         [["iOS simulator", "unmeasured", "no runtime"]])


class RuntimeSelectionTests(unittest.TestCase):
    runtime_id = "com.apple.CoreSimulator.SimRuntime.iOS-27-2"
    build = "24B8117"
    pins = {"MATHML_GATE_IOS_RUNTIME": runtime_id, "MATHML_GATE_IOS_BUILD": build}

    @staticmethod
    def runtime(identifier=runtime_id, build=build, version="27.2", available=True, device=True):
        return {"identifier": identifier, "buildversion": build, "version": version,
                "platform": "iOS", "isAvailable": available,
                "supportedDeviceTypes": [{"name": gate.DEVICE, "identifier": "phone"}] if device else []}

    def select(self, runtimes, pins=None):
        with mock.patch.dict(os.environ, self.pins if pins is None else pins, clear=True), \
                mock.patch.object(gate.lifecycle, "command", return_value=json.dumps({"runtimes": runtimes})):
            return gate.simulator_identities()

    def test_the_pin_wins_over_newer_installed_beta_or_release_runtimes_in_any_order(self):
        expected = self.runtime()
        newer = [self.runtime("com.apple.CoreSimulator.SimRuntime.iOS-27-2", "24B5110a", "27.2"),
                 self.runtime("com.apple.CoreSimulator.SimRuntime.iOS-27-1", "24A94401", "27.1")]
        for runtimes in ([expected, *newer], [*reversed(newer), expected]):
            with self.subTest(runtimes=runtimes):
                self.assertEqual(self.select(runtimes), (expected, expected["supportedDeviceTypes"][0]))

    def test_the_build_pin_disambiguates_a_runtime_identifier_shared_with_another_build(self):
        expected = self.runtime()
        for runtimes in ([self.runtime(build="24A5423a"), expected],
                         [expected, self.runtime(build="24A5423a")]):
            self.assertEqual(self.select(runtimes)[0], expected)

    def test_absent_partial_or_invalid_pins_are_unmeasured(self):
        for pins in ({}, {"MATHML_GATE_IOS_RUNTIME": self.runtime_id}, {"MATHML_GATE_IOS_BUILD": self.build},
                     {**self.pins, "MATHML_GATE_IOS_RUNTIME": "iOS-27-2"},
                     {**self.pins, "MATHML_GATE_IOS_BUILD": ""},
                     {**self.pins, "MATHML_GATE_IOS_BUILD": "24B8117 "}):
            with self.subTest(pins=pins), self.assertRaisesRegex(gate.Unmeasured, "MATHML_GATE_IOS"):
                self.select([self.runtime()], pins)

    def test_missing_or_wrong_build_never_falls_back_to_another_runtime(self):
        for runtimes in ([], [self.runtime(build="24A5423a")],
                         [self.runtime("com.apple.CoreSimulator.SimRuntime.iOS-27-1", "24A94401", "27.1")]):
            with self.subTest(runtimes=runtimes), self.assertRaisesRegex(gate.Unmeasured, "24B8117"):
                self.select(runtimes)

    def test_unavailable_wrong_platform_or_incompatible_runtime_is_unmeasured(self):
        for runtime in (self.runtime(available=False), self.runtime(device=False),
                        {**self.runtime(), "platform": "tvOS"}, {**self.runtime(), "version": None},
                        {**self.runtime(), "supportedDeviceTypes": [{"name": gate.DEVICE}]}):
            with self.subTest(runtime=runtime), self.assertRaises(gate.Unmeasured):
                self.select([runtime])

    def test_multiple_exact_matches_are_unmeasured(self):
        with self.assertRaisesRegex(gate.Unmeasured, "ambiguous"):
            self.select([self.runtime(), self.runtime()])

    def test_an_unreadable_runtime_listing_is_unmeasured(self):
        for error in (subprocess.CalledProcessError(1, "simctl list"),
                      subprocess.TimeoutExpired("simctl list", 120)):
            with self.subTest(error=error), mock.patch.dict(os.environ, self.pins, clear=True), \
                    mock.patch.object(gate.lifecycle, "command", side_effect=error), \
                    self.assertRaisesRegex(gate.Unmeasured, "cannot list installed iOS runtimes"):
                gate.simulator_identities()

    def test_the_configured_lane_assigns_both_pins_explicitly(self):
        command = json.loads((gate.ROOT / "queuekeeper.json").read_text())["lanes"]["gate-ios"]["command"]
        self.assertEqual(command, ["env", *[f"{key}={value}" for key, value in self.pins.items()],
                                   "python3", "scripts/gate.py", "--suite", "ios"])


class SimulatorTests(unittest.TestCase):
    """The iOS suite runs on a member of the project's pool, which Queuekeeper takes and releases."""

    runtime = {"version": "27.2", "buildversion": "24B1", "identifier": "com.apple.CoreSimulator.SimRuntime.iOS-27-2"}
    device_type = {"identifier": "com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro"}

    def ios_suite(self, member):
        commands = []
        def run(command, **_):
            commands.append([str(part) for part in command])
            if "--test-ios-limits" in commands[-1]:
                return 0, "test result: ok. 2 passed; 0 failed; 0 ignored;"
            return 0, xctest_log(814)
        with mock.patch.object(gate, "run", side_effect=run), \
                mock.patch.object(gate, "build_core"), \
                mock.patch.object(gate, "BUILD", Path("/nonexistent/gate")), \
                mock.patch.object(gate, "simulator_identities", return_value=(self.runtime, self.device_type)), \
                mock.patch.object(gate, "verify_runtime"), \
                mock.patch.object(gate.pool, "member", member), \
                contextlib.redirect_stdout(io.StringIO()):
            return gate.ios_suite(), commands

    def test_the_pool_is_the_one_queuekeeper_json_names(self):
        self.assertEqual(gate.POOL, "MathMotif")

    def test_the_suite_runs_on_a_pool_member_of_the_chosen_kind(self):
        member = mock.Mock(return_value=contextlib.nullcontext(mock.Mock(udid="0F0E0D0C-0B0A-0908-0706-050403020100")))
        result, commands = self.ios_suite(member)
        self.assertEqual(result, "814 tests passed, none skipped; 2 Rust tests passed, none ignored")
        self.assertEqual(commands[1], [str(gate.RUST_CORE), "--test-ios-limits",
                                      "0F0E0D0C-0B0A-0908-0706-050403020100"])
        self.assertEqual(member.call_args.args, ("MathMotif", "com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro",
                                                 "com.apple.CoreSimulator.SimRuntime.iOS-27-2"))
        self.assertEqual(member.call_args.kwargs["boot_timeout"], 600)
        self.assertEqual(commands[0][commands[0].index("-destination") + 1],
                         "platform=iOS Simulator,id=0F0E0D0C-0B0A-0908-0706-050403020100")

    def test_the_result_bundle_counts_the_ios_suite(self):
        bundle = BundleResults(executed=813, skipped=1, unmeasured=[])
        member = mock.Mock(return_value=contextlib.nullcontext(mock.Mock(udid="UDID")))
        with tempfile.TemporaryDirectory() as directory, \
                mock.patch.object(gate, "BUILD", Path(directory)), \
                mock.patch.object(gate.matrix, "bundle_results", return_value=bundle) as read:
            def run(command, **_):
                (Path(directory) / "ios.xcresult").mkdir()
                return 0, "** TEST SUCCEEDED **\n"
            with mock.patch.object(gate, "run", side_effect=run), \
                    mock.patch.object(gate, "simulator_identities", return_value=(self.runtime, self.device_type)), \
                    mock.patch.object(gate, "verify_runtime"), mock.patch.object(gate.pool, "member", member), \
                    contextlib.redirect_stdout(io.StringIO()), \
                    self.assertRaisesRegex(gate.Failed, "1 of 814 tests skipped"):
                gate.ios_suite()
        self.assertEqual(read.call_args.args, (Path(directory) / "ios.xcresult", "iOS"))

    def test_a_boot_past_its_limit_is_unmeasured(self):
        timed_out = gate.pool.BootTimedOut("MathMotif iPhone 17 Pro 1 did not finish booting within 600s")
        with self.assertRaisesRegex(gate.Unmeasured, "did not finish booting within 600s"):
            self.ios_suite(mock.Mock(side_effect=timed_out))

    def test_a_failed_boot_or_simctl_failure_is_unmeasured(self):
        for error in (RuntimeError("MathMotif iPhone 17 Pro 1 failed to boot (status 149)"),
                      RuntimeError("simctl list failed with status 1"), OSError("the device record is unreadable")):
            with self.subTest(error=error), self.assertRaisesRegex(gate.Unmeasured, "no booted member of the "
                                                                   "MathMotif simulator pool"):
                self.ios_suite(mock.Mock(side_effect=error))

    def test_a_member_whose_shutdown_cannot_be_confirmed_leaves_the_step_unmeasured(self):
        @contextlib.contextmanager
        def member(*_, **__):
            yield mock.Mock(udid="UDID")
            raise RuntimeError("its reservation is kept for recovery")
        with self.assertRaisesRegex(gate.Unmeasured, "tests passed, none skipped.*, but its reservation is kept"):
            self.ios_suite(member)

    def test_a_failed_suite_still_fails_on_its_member(self):
        member = mock.Mock(return_value=contextlib.nullcontext(mock.Mock(udid="UDID")))
        with mock.patch.object(gate, "swift_tests", side_effect=gate.Failed("1 of 814 tests failed")):
            with self.assertRaisesRegex(gate.Failed, "1 of 814 tests failed"):
                self.ios_suite(member)


class RuntimeVerificationTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.identity = self.root / "System/Library/CoreServices/SystemVersion.plist"
        self.identity.parent.mkdir(parents=True)
        self.device = mock.Mock(udid="0F0E0D0C-0B0A-0908-0706-050403020100")
        self.runtime = {"version": "27.2", "buildversion": "24B8117", "identifier": RuntimeSelectionTests.runtime_id}

    def verify(self, identity):
        self.identity.write_bytes(plistlib.dumps(identity))
        with mock.patch.object(gate.lifecycle, "command", return_value=str(self.root)) as command, \
                contextlib.redirect_stdout(io.StringIO()):
            gate.verify_runtime(self.device, self.runtime)
        command.assert_called_once_with("getenv", self.device.udid, "SIMULATOR_ROOT")

    def test_a_matching_booted_runtime_is_verified(self):
        self.verify({"ProductVersion": "27.2", "ProductBuildVersion": "24B8117"})

    def test_wrong_booted_version_or_build_is_unmeasured(self):
        for version, build in (("27.0", "24A434"), ("27.2", "24B5110a")):
            with self.subTest(version=version, build=build), self.assertRaisesRegex(gate.Unmeasured, "not pinned"):
                self.verify({"ProductVersion": version, "ProductBuildVersion": build})

    def test_unreadable_or_malformed_runtime_identity_is_unmeasured(self):
        for data in (None, b"invalid plist", plistlib.dumps({"ProductVersion": "27.0"})):
            if data is not None:
                self.identity.write_bytes(data)
            with self.subTest(data=data), \
                    mock.patch.object(gate.lifecycle, "command", return_value=str(self.root)), \
                    self.assertRaisesRegex(gate.Unmeasured, "cannot verify the booted runtime"):
                gate.verify_runtime(self.device, self.runtime)

    def test_an_unreadable_simulator_environment_is_unmeasured(self):
        for result in (subprocess.CalledProcessError(1, "simctl getenv"),
                       subprocess.TimeoutExpired("simctl getenv", 120), ""):
            with self.subTest(result=result), \
                    mock.patch.object(gate.lifecycle, "command", side_effect=result if isinstance(result, Exception) else None,
                                      return_value=result), \
                    self.assertRaisesRegex(gate.Unmeasured, "cannot verify the booted runtime"):
                gate.verify_runtime(self.device, self.runtime)

    def test_an_unverified_runtime_is_released_without_running_tests(self):
        released = []
        @contextlib.contextmanager
        def member(*_, **__):
            try:
                yield self.device
            finally:
                released.append(self.device.udid)
        self.identity.write_bytes(plistlib.dumps({"ProductVersion": "27.2", "ProductBuildVersion": "24A5423a"}))
        errors = (None, subprocess.TimeoutExpired("simctl getenv", 120),
                  subprocess.CalledProcessError(1, "simctl getenv"))
        for error in errors:
            with self.subTest(error=error), \
                    mock.patch.object(gate, "simulator_identities", return_value=(self.runtime, {"identifier": "phone"})), \
                    mock.patch.object(gate, "BUILD", self.root / "build"), \
                    mock.patch.object(gate.pool, "member", member), \
                    mock.patch.object(gate.lifecycle, "command", return_value=str(self.root), side_effect=error), \
                    mock.patch.object(gate, "build_core"), \
                mock.patch.object(gate, "run") as run, contextlib.redirect_stdout(io.StringIO()), \
                    self.assertRaises(gate.Unmeasured):
                gate.ios_suite()
            run.assert_not_called()
        self.assertEqual(released, [self.device.udid] * len(errors))


class OutcomeTests(unittest.TestCase):
    def outcome(self, *results, suites=()):
        def step(result):
            def run():
                if isinstance(result, Exception): raise result
                return result
            return run
        with mock.patch.object(gate, "tree", return_value=b""), \
                mock.patch.object(gate, "suites", return_value=list(suites)), contextlib.redirect_stdout(io.StringIO()):
            return gate.gate(checks=[(f"step {index}", step(result)) for index, result in enumerate(results)])

    def test_only_a_run_of_passed_steps_exits_0(self):
        self.assertEqual(self.outcome("passed", "passed"), 0)
        self.assertEqual(self.outcome("passed", gate.Unmeasured("no simulator")), 3)
        self.assertEqual(self.outcome(gate.Unmeasured("no simulator"), gate.Failed("1 failed")), 1)

    def test_a_step_that_outlasts_its_hang_bound_is_unmeasured(self):
        hung = subprocess.TimeoutExpired(["xcrun", "simctl", "list"], 120)
        self.assertEqual(self.outcome("passed", hung), 3)
        self.assertEqual(self.outcome(hung, gate.Failed("1 failed")), 1)

    def test_a_suite_counts_toward_the_gates_outcome(self):
        self.assertEqual(self.outcome("passed", suites=[("iOS simulator", "passed", "814 tests passed")]), 0)
        self.assertEqual(self.outcome("passed", suites=[("iOS simulator", "unmeasured", "no runtime")]), 3)
        self.assertEqual(self.outcome("passed", suites=[("macOS debug", "failed", "1 of 814 tests failed"),
                                                        ("iOS simulator", "unmeasured", "no runtime")]), 1)

    def test_a_step_that_changes_the_checkout_fails_the_gate(self):
        states = iter([b"", b" M src/bindings/apple/Sources/MathMotif/Glyph.swift\0"])
        with mock.patch.object(gate, "tree", side_effect=lambda: next(states)), \
                mock.patch.object(gate, "suites", return_value=[]), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(gate.gate(checks=[("step", lambda: "passed")]), 1)

    def test_the_checks_alone_run_no_suite(self):
        def failing():
            raise gate.Failed("1 failed")
        with mock.patch.object(gate, "tree", return_value=b""), \
                mock.patch.object(gate, "suites", side_effect=AssertionError("the suites ran")), \
                contextlib.redirect_stdout(io.StringIO()) as output:
            self.assertEqual(gate.gate(checks=[("step", lambda: "passed")], alone=True), 0)
            self.assertEqual(gate.gate(checks=[("step", failing)], alone=True), 1)
        self.assertIn("=== Checks for ", output.getvalue())
        states = iter([b"", b"?? scripts/tests/left-behind.txt\0"])
        with mock.patch.object(gate, "tree", side_effect=lambda: next(states)), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(gate.gate(checks=[("step", lambda: "passed")], alone=True), 1)

    def test_arguments_other_than_serial_setup_checks_or_one_suite_are_refused(self):
        for arguments in (["--filter", "Speech"], ["--suite"], ["--suite", "watchos"], ["--serial", "--setup"],
                          ["--suite", "ios", "--filter", "Speech"], ["--checks", "--serial"], ["--checks", "path case"],
                          ["--queued-suites", "--checks"], ["--queued-suites", "--serial"]):
            with self.subTest(arguments=arguments), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(gate.main(arguments), 2)

    def test_the_queued_suites_still_check_the_checkout_and_report_missing_results(self):
        with mock.patch.object(gate.signal, "signal"), mock.patch.object(gate, "report"), \
                mock.patch.object(gate, "head", return_value="commit"), mock.patch.object(gate, "suites") as suites:
            suites.return_value = [("iOS simulator", "unmeasured", "no measurement")]
            with mock.patch.object(gate, "tree", return_value=b""):
                self.assertEqual(gate.main(["--queued-suites"]), 3)
            suites.return_value = []
            with mock.patch.object(gate, "tree", side_effect=[b"", b"?? added"]):
                self.assertEqual(gate.main(["--queued-suites"]), 1)

    def test_serial_runs_the_whole_gate_with_its_suites_one_at_a_time(self):
        with mock.patch.object(gate, "gate", return_value=0) as whole, mock.patch.object(gate, "suite") as one, \
                mock.patch.object(gate.signal, "signal"):
            self.assertEqual(gate.main(["--serial"]), 0)
            self.assertEqual(gate.main([]), 0)
            self.assertEqual(gate.main(["--checks"]), 0)
            gate.main(["--suite", "corpus"])
        self.assertEqual(whole.call_args_list, [mock.call(serial=True), mock.call(serial=False), mock.call(alone=True)])
        one.assert_called_once_with("corpus")


if __name__ == "__main__":
    unittest.main()
