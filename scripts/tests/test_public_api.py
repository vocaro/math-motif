"""The records of each package's public API, and what compares them: tools/publicapi/public_api.py.

The gate's suites compare the records with the sources, which takes a compiler. These tests take none.
"""
import contextlib
import io
import json
from pathlib import Path
import re
import sys
import tomllib
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import gate  # noqa: E402

sys.path.insert(0, str(gate.ROOT / "tools/publicapi"))
import public_api  # noqa: E402

KOTLIN = gate.ROOT / "src/bindings/android/api/math-motif.api"


def symbol(precise, path, declaration, access="public"):
    return {"identifier": {"precise": precise}, "pathComponents": path, "accessLevel": access,
            "declarationFragments": [{"spelling": part} for part in declaration]}


class PublicApiTests(unittest.TestCase):
    def run_main(self, *arguments, api):
        """The exit status and what is printed, for a package whose API is now `api`."""
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(sys, "argv", ["public_api.py", *arguments]), \
                mock.patch.object(public_api, "rust_api", api), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            return public_api.main(), out.getvalue(), err.getvalue()

    def test_a_check_passes_only_for_the_recorded_api(self):
        recorded = public_api.RECORDS["rust"].read_text(encoding="utf-8")
        status, printed, _ = self.run_main("check", "rust", api=lambda: recorded)
        self.assertEqual((status, printed), (0, f"{len(recorded.splitlines())} public declarations of the rust "
                                                "package are as recorded\n"))
        first, rest = recorded.split("\n", 1)
        status, printed, _ = self.run_main("check", "rust", api=lambda: f"{first} changed\n{rest}")
        self.assertEqual(status, 1)
        self.assertIn(f"-{first}\n+{first} changed\n", printed)
        self.assertIn("public_api.py update rust`", printed)

    def test_an_api_that_cannot_be_read_is_not_a_pass(self):
        def unavailable():
            raise public_api.Unavailable("no compiler")
        self.assertEqual(self.run_main("check", "rust", api=unavailable), (2, "", "no compiler\n"))
        self.assertEqual(self.run_main("check", "rust", api=lambda: "\n"),
                         (2, "", "the rust package showed no public API\n"))

    def test_the_gate_tells_a_difference_from_an_api_it_could_not_read(self):
        with mock.patch.object(gate, "run", return_value=(0, "$ x\n3 public declarations\n")):
            self.assertEqual(gate.public_api("rust"), "3 public declarations")
        for status, error in ((1, gate.Failed), (2, gate.Unmeasured)):
            with mock.patch.object(gate, "run", return_value=(status, "")), self.assertRaises(error):
                gate.public_api("rust")

    def test_a_swift_symbol_is_a_line_with_its_signature(self):
        graph = {"symbols": [
            symbol("s:A", ["Style"], ["struct", " ", "Style"]),
            symbol("s:B", ["Style", "scale(by:)"], ["func", " ", "scale", "(by: Double)\n  -> Style"]),
            symbol("s:C", ["Provider"], ["protocol", " ", "Provider"]),
            symbol("s:SQ::SYNTHESIZED::s:A", ["Style", "!=(_:_:)"], ["static func != "])],
            "relationships": [
                {"kind": "conformsTo", "source": "s:A", "target": "s:C"},
                {"kind": "conformsTo", "source": "s:A", "target": "s:SQ", "targetFallback": "Swift.Equatable"},
                {"kind": "memberOf", "source": "s:B", "target": "s:A"}]}
        self.assertEqual(public_api.swift_lines([graph]),
                         "Provider: public protocol Provider\n"
                         "Style.scale(by:): public func scale(by: Double) -> Style\n"
                         "Style: conformsTo Provider\n"
                         "Style: conformsTo Swift.Equatable\n"
                         "Style: public struct Style\n")

    def test_every_package_has_a_record_of_its_api(self):
        for path, declaration in ((public_api.RECORDS["rust"], "pub fn math_motif::layout::layout<"),
                                  (public_api.RECORDS["swift"], "public struct MathStyle"),
                                  (KOTLIN, "public final class com/vocaro/mathmotif/MathStyle ")):
            with self.subTest(path=path):
                self.assertIn(declaration, path.read_text(encoding="utf-8"))

    def test_java_cannot_call_the_native_methods(self):
        """The record leaves out what is synthetic or `internal`, so that no member of `Native` is in it."""
        source = (gate.ROOT / "src/bindings/android/src/main/kotlin/com/vocaro/mathmotif/Native.kt").read_text()
        lines = [line.strip() for line in source.splitlines()]
        members = [index for index, line in enumerate(lines)
                   if " fun " in f" {line}" or line.startswith("const val")]
        self.assertGreaterEqual(len(members), 40)
        self.assertEqual([lines[index] for index in members
                          if "@JvmSynthetic" not in lines[index] + lines[index - 1]], [])
        self.assertNotIn("mathmotif/Native ", KOTLIN.read_text(encoding="utf-8"))

    def test_the_rust_tool_is_pinned(self):
        folder = gate.ROOT / "tools/publicapi"
        manifest = tomllib.loads((folder / "Cargo.toml").read_text())
        locked = {each["name"]: each["version"] for each in tomllib.loads((folder / "Cargo.lock").read_text())["package"]}
        self.assertEqual(manifest["dependencies"], {"public-api": f"={locked['public-api']}"})

    def test_the_platform_gates_toolchain_names_the_kotlin_validator(self):
        """Gradle runs offline there, so a Mac needs the validator that the build names in its cache."""
        build = (gate.ROOT / "src/bindings/android/build.gradle.kts").read_text()
        version = re.search(r'binary-compatibility-validator"\) version "([\d.]+)"', build)[1]
        tools = json.loads((gate.ROOT / "queuekeeper.json").read_text())["toolchains"]["platform-gate-tools"]["tools"]
        self.assertTrue(tools["android-gradle-plugin"]["verify"]["command"][-1]
                        .endswith(f"/binary-compatibility-validator/{version}"))


if __name__ == "__main__":
    unittest.main()
