"""The generated tables and the crate license report, against what their generators write now.

Each generator in tools/rust has a --check that regenerates in memory and compares. A check passes only
after it compared, so each needs on this machine what its generator reads, and fails without it:

- the operator dictionary and the mathvariant mappings: the tables of w3c/mathml-core that
  tools/rust/mathml-core-pins.json pins, which `python3 tools/rust/mathml_core.py fetch` downloads into the
  gate's cache;
- the mirrored characters: a Python whose unicodedata is of the Unicode version the table names, which is
  this Python, the one in the gate's tool environment or one in PATH;
- the license report: the pinned Rust's cargo, and Cargo's copies of the crates in src/Cargo.lock.
"""
import contextlib
import functools
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pins

TOOLS = pins.ROOT / "tools/rust"
sys.path.insert(0, str(TOOLS))
import bidi_mirrored
import generated_file
import mathml_core


@functools.cache
def unicode_python(version):
    """A Python whose unicodedata is of that Unicode version, with the ones that were tried."""
    in_path = sorted({str(path) for folder in os.get_exec_path() for path in Path(folder).glob("python3*")
                      if re.fullmatch(r"python3(\.\d+)?", path.name)})
    # The gate's tool environments, which are beside its copy of the pinned tables.
    environments = sorted(map(str, mathml_core.cache().parents[1].glob("tools-venv-*/bin/python")))
    tried = [sys.executable, *environments, *in_path]
    for python in tried:
        try:
            found = subprocess.run([python, "-c", "import unicodedata; print(unicodedata.unidata_version)"],
                                   capture_output=True, text=True, timeout=60)
        except (OSError, subprocess.TimeoutExpired):
            continue
        if found.returncode == 0 and found.stdout.strip() == version:
            return python, tried
    return None, tried


class GeneratedFileTests(unittest.TestCase):
    """Each file that a generator in tools/rust writes is what that generator writes now."""

    def check(self, script, *arguments, python=sys.executable, env=None):
        return subprocess.run([python, "-B", TOOLS / script, "--check", *arguments], cwd=pins.ROOT,
                              env={**os.environ, **(env or {})}, capture_output=True, text=True, timeout=600)

    def mirrored_python(self):
        python, tried = unicode_python(bidi_mirrored.UNICODE)
        if not python:
            self.fail(f"src/core/src/bidi/mirrored.rs cannot be compared: no Python here has Unicode "
                      f"{bidi_mirrored.UNICODE}. Tried {', '.join(tried)}.")
        return python

    def pinned_cargo(self):
        found = {}
        for name in ("cargo", "rustc"):
            try:
                found[name.upper()] = subprocess.run(["rustup", "which", "--toolchain", pins.RUST, name], check=True,
                                                     capture_output=True, text=True, timeout=30).stdout.strip()
            except (OSError, subprocess.CalledProcessError) as error:
                self.fail(f"doc/licenses/RUST-CRATES.txt cannot be compared: no {name} of Rust {pins.RUST}: {error}")
        return found

    def generators(self):
        """Each generator's script and file, with the Python and the environment its check runs in."""
        return [("operator_dictionary.py", "src/core/src/operator/core.rs", {}),
                ("math_variants.py", "src/core/src/variant/core.rs", {}),
                ("bidi_mirrored.py", "src/core/src/bidi/mirrored.rs", {"python": self.mirrored_python()}),
                ("crate_licenses.py", "doc/licenses/RUST-CRATES.txt", {"env": self.pinned_cargo()})]

    def assert_current(self, result, file):
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(f"{file} is what", result.stdout)

    def test_the_operator_dictionary_is_what_its_generator_writes(self):
        self.assert_current(self.check("operator_dictionary.py"), "src/core/src/operator/core.rs")

    def test_the_mathvariant_mappings_are_what_their_generator_writes(self):
        self.assert_current(self.check("math_variants.py"), "src/core/src/variant/core.rs")

    def test_the_mirrored_characters_are_what_their_generator_writes(self):
        self.assert_current(self.check("bidi_mirrored.py", python=self.mirrored_python()),
                            "src/core/src/bidi/mirrored.rs")

    def test_the_crate_license_report_is_what_its_generator_writes(self):
        self.assert_current(self.check("crate_licenses.py", env=self.pinned_cargo()), "doc/licenses/RUST-CRATES.txt")

    def test_a_changed_line_fails_each_check_and_names_the_file(self):
        with tempfile.TemporaryDirectory() as directory:
            for script, file, how in self.generators():
                with self.subTest(file=file):
                    lines = (pins.ROOT / file).read_text(encoding="utf-8").split("\n")
                    middle = next(index for index in range(len(lines) // 2, len(lines)) if lines[index].strip())
                    changed = Path(directory) / Path(file).name
                    changed.write_text("\n".join(lines[:middle] + [lines[middle] + " edited"] + lines[middle + 1:]),
                                       encoding="utf-8")
                    result = self.check(script, "--output", changed, **how)
                    self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                    self.assertIn(f"{changed} differs from what", result.stderr)
                    self.assertIn(f"-{lines[middle]} edited\n+{lines[middle]}\n", result.stdout)

    def settled(self, held, text):
        """What a check prints and how it ends for a file that holds some bytes, or with None is absent."""
        with tempfile.TemporaryDirectory() as directory:
            file = Path(directory) / "file"
            if held is not None:
                file.write_bytes(held)
            printed = io.StringIO()
            try:
                with contextlib.redirect_stdout(printed):
                    generated_file.settle(file, text, True, "generate")
            except SystemExit as stopped:
                return printed.getvalue(), str(stopped.code).replace(str(file), "FILE")
            return printed.getvalue().replace(str(file), "FILE"), None

    def test_a_check_passes_only_for_the_same_bytes(self):
        self.assertEqual(self.settled(b"one\ntwo\n", "one\ntwo\n"), ("FILE is what `generate` writes\n", None))
        for held, shown in ((b"one\ntwo", "differ only in their line endings or their last newline"),
                            (b"one\r\ntwo\r\n", "differ only in their line endings or their last newline"),
                            (b"one\n2\n", "-2\n+two\n"), (b"", "+one\n+two\n")):
            with self.subTest(held=held):
                printed, stopped = self.settled(held, "one\ntwo\n")
                self.assertIn(shown, printed)
                self.assertRegex(stopped, "^FILE differs from what `generate` writes")
        self.assertRegex(self.settled(None, "one\n")[1], "^FILE could not be read: ")

    def test_a_long_difference_is_cut_short(self):
        printed, _ = self.settled(b"", "".join(f"{line}\n" for line in range(500)))
        self.assertEqual(len(printed.splitlines()), generated_file.SHOWN + 1)
        self.assertRegex(printed, r"\.\.\. and 4\d\d more lines\n$")

    def test_a_check_without_the_pinned_tables_fails_and_says_how_to_fetch_them(self):
        with tempfile.TemporaryDirectory() as directory:
            for script in ("operator_dictionary.py", "math_variants.py"):
                with self.subTest(script=script):
                    result = self.check(script, directory)
                    self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                    self.assertRegex(result.stderr, rf"^{re.escape(directory)}/tables/\S+\.html is missing\. Run "
                                                    rf"`python3 tools/rust/mathml_core\.py fetch {re.escape(directory)}`")
                    self.assertEqual(result.stdout, "")

    def test_a_table_that_differs_from_its_pin_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            (Path(directory) / "tables").mkdir()
            for entry in mathml_core.pins()["files"]:
                (Path(directory) / entry["path"]).write_text("<table></table>\n")
            for script in ("operator_dictionary.py", "math_variants.py"):
                with self.subTest(script=script):
                    result = self.check(script, directory)
                    self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                    self.assertRegex(result.stderr, r"is not the table of w3c/mathml-core [0-9a-f]{40}: its SHA-256")

    def test_writing_names_its_tables(self):
        """Only a check reads the fetched tables unnamed: a generator that writes is told where to read."""
        for command in (["operator_dictionary.py"], ["operator_dictionary.py", "generate"], ["math_variants.py"]):
            with self.subTest(command=command):
                result = subprocess.run([sys.executable, "-B", TOOLS / command[0], *command[1:]], cwd=pins.ROOT,
                                        capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                self.assertIn("SOURCES", result.stderr)

    def test_another_unicode_version_is_refused(self):
        with mock.patch.object(bidi_mirrored.unicodedata, "unidata_version", "1.1.0"):
            with self.assertRaisesRegex(generated_file.Unavailable, f"Unicode {bidi_mirrored.UNICODE}, and this Python, "
                                                                    ".* has Unicode 1.1.0"):
                bidi_mirrored.generate()

    def test_the_license_check_without_cargo_or_its_crates_fails(self):
        for cargo, message in (("/nonexistent/cargo", "/nonexistent/cargo is not installed"),
                               (shutil.which("false"), "exited 1")):
            with self.subTest(cargo=cargo):
                result = self.check("crate_licenses.py", env={"CARGO": cargo})
                self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                self.assertIn(message, result.stderr)

    def test_the_license_check_runs_cargo_offline(self):
        """The gate has no network: a check must fail for a crate that Cargo lacks, not download it."""
        with tempfile.TemporaryDirectory() as directory:
            record = Path(directory) / "arguments"
            cargo = Path(directory) / "cargo"
            cargo.write_text(f'#!/bin/sh\necho "$*" >> "{record}"\nexit 1\n')
            cargo.chmod(0o755)
            self.check("crate_licenses.py", env={"CARGO": str(cargo)})
            self.assertRegex(record.read_text(), r"^tree .*--locked --offline ")

    def test_the_license_notice_names_the_pinned_revision(self):
        notice = (pins.ROOT / "doc/licenses/W3C-LICENSE.txt").read_text(encoding="utf-8")
        self.assertIn(f"w3c/mathml-core revision {mathml_core.pins()['revision']}.", notice,
                      "doc/licenses/W3C-LICENSE.txt names another revision than tools/rust/mathml-core-pins.json")


class PinnedTableTests(unittest.TestCase):
    """tools/rust/mathml_core.py: where the pinned tables are, and fetching and pinning them."""

    TABLES = {"tables/a.html": b"<table>a</table>\n", "tables/b.html": b"<table>b</table>\n"}

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.folder = Path(scratch.name) / "sources"
        self.pins = Path(scratch.name) / "pins.json"
        self.pins.write_text(json.dumps({"repository": "w3c/mathml-core", "revision": "0" * 40, "files": [
            {"path": path, "sha256": mathml_core.digest(data)} for path, data in self.TABLES.items()]}))
        patched = mock.patch.object(mathml_core, "PINS", self.pins)
        patched.start()
        self.addCleanup(patched.stop)
        self.requested = []

    def served(self, tables=None):
        """What stands in for the network: it answers with the tables and records what was asked for."""
        tables = self.TABLES if tables is None else tables

        class Response:
            def __init__(self, data):
                self.data = data

            def __enter__(self):
                return self

            def __exit__(self, *_):
                return False

            def read(self, limit):
                return self.data[:limit]

        def open_url(url, timeout):
            self.requested.append(url)
            path = url.removeprefix(f"https://raw.githubusercontent.com/w3c/mathml-core/{'0' * 40}/")
            if path not in tables:
                raise OSError("HTTP Error 404: Not Found")
            return Response(tables[path])
        return open_url

    def quiet(self, *arguments, **named):
        with mock.patch("builtins.print"):
            return mathml_core.fetch(*arguments, **named)

    def test_fetching_fills_gaps_only(self):
        (self.folder / "tables").mkdir(parents=True)
        (self.folder / "tables/a.html").write_bytes(self.TABLES["tables/a.html"])
        self.assertEqual(self.quiet(self.folder, open_url=self.served()), 1)
        self.assertEqual(self.requested, [f"https://raw.githubusercontent.com/w3c/mathml-core/{'0' * 40}/tables/b.html"])
        self.assertEqual(mathml_core.table("tables/b.html", self.folder), "<table>b</table>\n")
        self.assertEqual(self.quiet(self.folder, open_url=self.served()), 0)
        self.assertEqual(len(self.requested), 1)

    def test_a_download_that_differs_from_its_pin_is_not_written(self):
        answers = {**self.TABLES, "tables/b.html": b"<table>another</table>\n"}
        with self.assertRaisesRegex(generated_file.Unavailable, "tables/b.html is not the pinned table"):
            self.quiet(self.folder, open_url=self.served(answers))
        self.assertEqual(sorted(path.name for path in (self.folder / "tables").iterdir()), ["a.html"])

    def test_a_failed_download_names_what_it_asked_for(self):
        with self.assertRaisesRegex(generated_file.Unavailable, "tables/a.html could not be downloaded: HTTP Error 404"):
            self.quiet(self.folder, open_url=self.served({}))

    def test_a_table_that_differs_from_its_pin_stops_the_fetch_and_is_kept(self):
        (self.folder / "tables").mkdir(parents=True)
        (self.folder / "tables/a.html").write_text("edited")
        with self.assertRaisesRegex(generated_file.Unavailable, "1 tables in .* differ from their pins and are kept"):
            self.quiet(self.folder, open_url=self.served())
        self.assertEqual(self.requested, [])
        self.assertEqual((self.folder / "tables/a.html").read_text(), "edited")

    def test_a_table_is_read_only_as_pinned(self):
        with self.assertRaisesRegex(generated_file.Unavailable, "tables/a.html is missing"):
            mathml_core.table("tables/a.html", self.folder)
        with self.assertRaisesRegex(generated_file.Unavailable, "does not pin tables/c.html"):
            mathml_core.table("tables/c.html", self.folder)

    def test_pinning_records_a_checkout_at_its_head_and_refuses_one_with_changed_tables(self):
        checkout = self.folder
        (checkout / "tables").mkdir(parents=True)
        for path in self.TABLES:
            (checkout / path).write_text("<table>new</table>\n")
        # Without the machine's own Git settings, such as commit signing.
        environment = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        for command in (["init", "--quiet"], ["add", "tables"],
                        ["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--quiet", "-m", "Tables"]):
            subprocess.run(["git", "-C", checkout, *command], env=environment, check=True, capture_output=True, timeout=60)
        head = subprocess.run(["git", "-C", checkout, "rev-parse", "HEAD"], capture_output=True, text=True,
                              check=True, timeout=60).stdout.strip()
        with mock.patch("builtins.print"):
            mathml_core.pin(checkout)
        self.assertEqual(mathml_core.pins(), {"repository": "w3c/mathml-core", "revision": head, "files": [
            {"path": path, "sha256": mathml_core.digest(b"<table>new</table>\n")} for path in self.TABLES]})
        self.assertEqual(mathml_core.table("tables/a.html", checkout), "<table>new</table>\n")
        (checkout / "tables/b.html").write_text("<table>changed</table>\n")
        with self.assertRaisesRegex(generated_file.Unavailable, "has tables that differ from its HEAD"):
            mathml_core.pin(checkout)
        self.assertEqual(mathml_core.pins()["revision"], head)


if __name__ == "__main__":
    unittest.main()
