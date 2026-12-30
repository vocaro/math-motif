import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "android-cargo.sh"


class AndroidCargoTests(unittest.TestCase):
    def profile_settings(self, **settings):
        """The profile settings that the script gives Cargo, for which `env` stands in here."""
        environment = {name: value for name, value in os.environ.items() if not name.startswith("CARGO_PROFILE_")}
        with tempfile.TemporaryDirectory() as ndk:
            (Path(ndk) / "toolchains/llvm/prebuilt/host/bin").mkdir(parents=True)
            result = subprocess.run([SCRIPT], env={**environment, "ANDROID_NDK_HOME": ndk, "CARGO": "env", **settings},
                                    capture_output=True, text=True, check=True)
        return {line for line in result.stdout.splitlines() if line.startswith("CARGO_PROFILE_")}

    def test_debug_builds_carry_line_tables_and_release_builds_are_left_alone(self):
        self.assertEqual(self.profile_settings(), {"CARGO_PROFILE_DEV_DEBUG=line-tables-only"})

    def test_a_setting_in_the_environment_wins(self):
        for value in ("full", "0"):
            with self.subTest(value=value):
                self.assertEqual(self.profile_settings(CARGO_PROFILE_DEV_DEBUG=value), {f"CARGO_PROFILE_DEV_DEBUG={value}"})


class AndroidRunnerTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.device = self.root / "device"
        self.device.mkdir()
        self.log = self.root / "calls"
        self.fixtures = self.root / "tests/fixtures"
        self.fixtures.mkdir(parents=True)
        (self.fixtures / "sample").write_text("first")
        self.fonts = self.root / "test fonts"
        self.fonts.mkdir()
        (self.fonts / "math.otf").write_text("font")
        scripts = self.root / "scripts"
        scripts.mkdir()
        self.runner = scripts / "android-run.sh"
        shutil.copy(SCRIPT.with_name(self.runner.name), self.runner)
        # The stand-in runs the device shell in a temporary tree. Reject every call for the wrong device.
        self.environment = {"PATH": f"{self.root}:{os.environ['PATH']}", "ANDROID_SERIAL": "emulator-5582",
                            "MATHML_FONT_DIRECTORY": str(self.fonts), "MATHML_REQUIRE_FONTS": "math.otf",
                            "DEVICE": str(self.device), "LOG": str(self.log)}
        self.executable("adb", r"""
[[ $ANDROID_SERIAL == emulator-5582 ]] || exit 76
echo "$*" >> "$LOG"
case $1 in
    shell)
        shift
        bash -c "${*//\/data\/local\/tmp/$DEVICE}" ;;
    push)
        shift
        if [[ $1 == --sync ]]; then shift; fi
        cp -R "$1" "$DEVICE/${2#/data/local/tmp/}" ;;
    *) exit 77 ;;
esac
""")
        self.executable("cargo", """
runner=$CARGO_TARGET_AARCH64_LINUX_ANDROID_RUNNER
"$runner" ./first "two words"
"$runner" ./second "two words"
""")
        for name in ("first", "second"):
            self.executable(name, """
[[ $1 == "two words" && $MATHML_REQUIRE_FONTS == math.otf ]] || exit 78
fixture=$MATHML_REPOSITORY/tests/fixtures/sample
if [[ -f $fixture ]]; then cat "$fixture"; else echo -n missing; fi
echo " $(basename "$0")"
[[ -f "$MATHML_FONT_DIRECTORY/math.otf" ]] || exit 73
""")
        (self.root / "toolchains/llvm/prebuilt/host/bin").mkdir(parents=True)

    def executable(self, name, body):
        path = self.root / name
        path.write_text("#!/bin/bash\nset -eu\n" + body)
        path.chmod(0o755)
        return path

    def batch(self):
        return subprocess.run([self.runner, "--with-inputs", SCRIPT, "test"], cwd=self.root, text=True,
                              env={**self.environment, "CARGO": str(self.root / "cargo"), "ANDROID_NDK_HOME": str(self.root)},
                              capture_output=True)

    def test_two_programs_share_inputs_on_the_selected_emulator(self):
        result = self.batch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), ["first first", "first second"])
        pushes = [line for line in self.log.read_text().splitlines() if line.startswith("push ")]
        self.assertEqual(len(pushes), 4)
        self.assertEqual(sum(str(self.fixtures) in line for line in pushes), 1)
        self.assertEqual(sum(str(self.fonts) in line for line in pushes), 1)
        self.assertEqual(list(self.device.iterdir()), [])

    def test_a_new_run_sees_changes_and_deletions(self):
        self.assertEqual(self.batch().returncode, 0)
        (self.fixtures / "sample").write_text("changed")
        self.assertEqual(self.batch().stdout.splitlines(), ["changed first", "changed second"])
        (self.fixtures / "sample").unlink()
        self.assertEqual(self.batch().stdout.splitlines(), ["missing first", "missing second"])
        (self.fonts / "math.otf").unlink()
        self.assertEqual(self.batch().returncode, 73)
        self.assertEqual(list(self.device.iterdir()), [])

    def test_an_input_transfer_failure_stops_before_cargo(self):
        self.environment["MATHML_FONT_DIRECTORY"] = str(self.root / "absent")
        self.assertNotEqual(self.batch().returncode, 0)
        self.assertNotIn("push --sync ./first", self.log.read_text())
        self.assertEqual(list(self.device.iterdir()), [])

    def test_a_standalone_runner_copies_its_own_inputs(self):
        result = subprocess.run([self.runner, "./first", "two words"], cwd=self.root, env=self.environment,
                                capture_output=True, text=True, check=True)
        self.assertEqual(result.stdout, "first first\n")
        self.assertEqual(list(self.device.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
