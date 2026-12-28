import os
from pathlib import Path
import subprocess
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "backend-options.sh"


class BackendOptionsTests(unittest.TestCase):
    def select(self, value=None, platform="", ink=None, input_formats=None):
        environment = dict(os.environ)
        environment.pop("MATH_MOTIF_ENCODINGS", None)
        environment.pop("MATH_MOTIF_INK", None)
        environment.pop("MATH_MOTIF_INPUT_FORMATS", None)
        if value is not None:
            environment["MATH_MOTIF_ENCODINGS"] = value
        if ink is not None:
            environment["MATH_MOTIF_INK"] = ink
        if input_formats is not None:
            environment["MATH_MOTIF_INPUT_FORMATS"] = input_formats
        return subprocess.run(["bash", "-c", 'source "$1" "$2"; echo "$mathml_encoding_backend ${mathml_cargo_backend_features[*]}"',
                               "backend-options", str(SCRIPT), platform], env=environment, capture_output=True, text=True)

    def test_default_and_native_omit_the_rust_feature(self):
        for value in (None, "auto", "native"):
            with self.subTest(value=value):
                result = self.select(value)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.strip(), "native --features mathml --features latex --features outline-ink")

    def test_rust_selects_the_cargo_feature(self):
        result = self.select("rust")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust --features mathml --features latex --features outline-ink --features encodings")

    def test_native_ink_selection(self):
        result = self.select(ink="native")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "native --features mathml --features latex")

    def test_apple_and_windows_use_the_native_ink_default(self):
        for platform in ("apple", "windows"):
            with self.subTest(platform=platform):
                result = self.select(platform=platform)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.strip(), "native --features mathml --features latex")
                result = self.select("rust", platform=platform, ink="rust")
                self.assertEqual(result.stdout.strip(), "rust --features mathml --features latex --features outline-ink --features encodings")

    def test_mathml_only_omits_latex(self):
        result = self.select("rust", input_formats="mathml")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust --features mathml --features outline-ink --features encodings")

    def test_latex_only_omits_xml_and_encodings(self):
        result = self.select("rust", input_formats="latex")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "none --features latex --features outline-ink")

    def test_explicit_both_matches_the_default(self):
        self.assertEqual(self.select(input_formats="both").stdout, self.select().stdout)

    def test_invalid_selection_fails(self):
        result = self.select("unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_ENCODINGS", result.stderr)
        result = self.select(ink="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_INK", result.stderr)
        result = self.select(input_formats="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_INPUT_FORMATS", result.stderr)


class WindowsBuildTests(unittest.TestCase):
    """The backends of scripts/build-windows.sh. A library for another system has neither DirectWrite nor
    Windows's decoder, so one without Rust's ink could open no font."""

    MAC, WINDOWS = "Darwin", "MINGW64_NT-10.0-26100"
    MSVC, APPLE = "x86_64-pc-windows-msvc", "aarch64-apple-darwin"

    def build(self, system, *arguments, **selection):
        """Run the script as on `system`, with a rustup that prints its arguments in place of the real one."""
        with tempfile.TemporaryDirectory() as directory:
            for name, body in (("rustup", 'echo "$@"'), ("uname", f"echo {system}")):
                command = Path(directory) / name
                command.write_text(f"#!/bin/sh\n{body}\n")
                command.chmod(0o755)
            environment = {name: value for name, value in os.environ.items()
                           if not name.startswith("MATH_MOTIF_") and name != "CARGO_BUILD_TARGET"}
            environment.update(selection, PATH=f"{directory}{os.pathsep}{environment['PATH']}")
            return subprocess.run(["bash", SCRIPT.with_name("build-windows.sh"), *arguments], env=environment,
                                  capture_output=True, text=True, timeout=60)

    def test_the_defaults_are_native_for_windows_alone(self):
        for system, arguments, environment, is_native in (
                (self.WINDOWS, (), {}, True),
                (self.WINDOWS, ("--target", self.MSVC), {}, True),
                (self.MAC, ("--target", self.MSVC), {}, True),
                (self.MAC, (f"--target={self.MSVC}",), {}, True),
                (self.MAC, (), {"CARGO_BUILD_TARGET": self.MSVC}, True),
                (self.MAC, (), {}, False),
                (self.MAC, (), {"MATH_MOTIF_INK": "auto", "MATH_MOTIF_ENCODINGS": "auto"}, False),
                (self.MAC, ("--target", self.APPLE), {}, False),
                ("Linux", (), {}, False)):
            with self.subTest(system=system, arguments=arguments, environment=environment):
                result = self.build(system, *arguments, **environment)
                self.assertEqual(result.returncode, 0, result.stderr)
                for feature in ("outline-ink", "rust-encodings"):
                    self.assertEqual(feature not in result.stdout.split(), is_native, result.stdout)
                self.assertTrue(result.stdout.strip().endswith(" ".join(arguments)), result.stdout)

    def test_native_ink_is_refused_for_another_system(self):
        result = self.build(self.MAC, MATH_MOTIF_INK="native")
        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stdout, "")
        self.assertIn("MATH_MOTIF_INK=rust", result.stderr)
        self.assertEqual(self.build(self.MAC, "--target", self.MSVC, MATH_MOTIF_INK="native").returncode, 0)


if __name__ == "__main__":
    unittest.main()
