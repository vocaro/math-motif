"""The runner of the fuzz targets, scripts/fuzz.py, with programs that stand in for the targets, and the lock
file of the targets against the one that the packages are built with."""
import contextlib
import io
from pathlib import Path
import sys
import tempfile
import tomllib
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import fuzz  # noqa: E402

# Stands in for the faults target: it fails for each fault as the real one does.
FAULTS = """for input; do :; done
case ${input##*/} in
    crash) echo 'a crash made on purpose' ;;
    hang) echo 'ERROR: libFuzzer: timeout after 2 seconds' ;;
    time) echo 'the input is over its budget of time: 11s' ;;
    memory) echo 'the input is over its budget of memory' ;;
    address) echo 'ERROR: AddressSanitizer: heap-buffer-overflow' ;;
    *) exit 0 ;;
esac >&2
exit 77"""
# Stands in for a target that finds an input that fails, and keeps it as libFuzzer does.
FINDS = """for argument; do case $argument in -artifact_prefix=*) echo input > "${argument#*=}crash-1" ;; esac; done
exit 77"""


class RunnerTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        for name in fuzz.TARGETS:
            self.program(name, "exit 0")
        self.program("faults", FAULTS)

    def program(self, name, script):
        path = self.folder / name
        path.write_text(f"#!/bin/bash\n{script}\n")
        path.chmod(0o755)

    def run_main(self, *arguments, tests_pass=True):
        errors = io.StringIO()
        with mock.patch.object(sys, "argv", ["fuzz.py", "--work", str(self.folder / "work"), "--seconds", "1", *arguments]), \
                mock.patch.object(fuzz, "program", self.folder.joinpath), mock.patch.object(fuzz, "build"), \
                mock.patch.object(fuzz, "test_c_interface", return_value=tests_pass), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(errors):
            return fuzz.main(), errors.getvalue()

    def test_a_run_that_finds_nothing_passes(self):
        self.assertEqual(self.run_main(), (0, ""))

    def test_an_input_that_fails_fails_the_run_and_the_other_targets_still_run(self):
        self.program("mathml", FINDS)
        self.program("font", FINDS)
        code, errors = self.run_main()
        self.assertEqual(code, 1)
        for name in ("mathml", "font"):
            self.assertIn(f"{name}: {self.folder}/work/failures/{name}/crash-1", errors)

    def test_a_target_that_fails_without_an_input_fails_the_run(self):
        self.program("ink", "exit 1")
        code, errors = self.run_main("ink")
        self.assertEqual((code, errors), (1, "FAILED\nink: exit 1, with no input kept\n"))

    def test_the_c_tests_fail_the_run(self):
        self.assertEqual(self.run_main("c-interface", tests_pass=False), (1, "FAILED\nc-interface: its tests failed\n"))

    def test_a_fault_that_passes_leaves_the_run_unmeasured(self):
        for name, message in fuzz.FAULTS.items():
            with self.subTest(fault=name):
                self.program("faults", f"[[ ${{@: -1}} != */{name} ]] || exit 0\n{FAULTS}")
                code, errors = self.run_main()
                self.assertEqual(code, 3)
                self.assertIn(f"was not found: {name}\n", errors)

    def test_an_input_within_its_budget_that_fails_leaves_the_run_unmeasured(self):
        self.program("faults", FAULTS.replace("*) exit 0 ;;", "*) ;;"))
        self.assertEqual(self.run_main()[0], 3)


class CrateTests(unittest.TestCase):
    def test_each_target_has_a_program_and_seeds(self):
        programs = [each["name"] for each in tomllib.loads((fuzz.CRATE / "Cargo.toml").read_text())["bin"]]
        self.assertEqual(programs, [*fuzz.TARGETS, "faults"])
        for name, inputs in fuzz.seeds().items():
            self.assertGreater(len(inputs), 10, name)

    def test_the_targets_are_built_with_the_crates_that_the_packages_have(self):
        def locked(path):
            found = {}
            for package in tomllib.loads((fuzz.ROOT / path).read_text())["package"]:
                found.setdefault(package["name"], set()).add(package["version"])
            return found
        shipped = locked("src/Cargo.lock")
        self.assertEqual({name: versions for name, versions in locked("src/fuzz/Cargo.lock").items()
                          if not versions <= shipped.get(name, versions)}, {},
                         "fuzzing another version of a crate than the packages have finds other faults: in src/fuzz, "
                         "run `cargo update NAME --precise VERSION` with the version in src/Cargo.lock")


if __name__ == "__main__":
    unittest.main()
