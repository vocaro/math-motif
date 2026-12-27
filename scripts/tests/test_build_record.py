"""The record that scripts/build-rust-core.sh keeps of a build, read back with its --record option."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]


class BuildRecordTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        (self.root / "scripts").mkdir()
        for name in ("build-rust-core.sh", "backend-options.sh"):
            shutil.copy(SCRIPTS / name, self.root / "scripts")

    def write(self, text):
        generated = self.root / "src/bindings/apple/generated"
        generated.mkdir(parents=True)
        (generated / "built-from").write_text(text)

    def read(self, *keys):
        result = subprocess.run([self.root / "scripts/build-rust-core.sh", "--record", *keys],
                                capture_output=True, text=True, timeout=60)
        return result.returncode, result.stdout

    def test_a_value_is_read_by_its_key(self):
        self.write("encodings=native\nsources=0a1b\nplatforms=macos ios-simulator\nink=\n")
        self.assertEqual(self.read("platforms"), (0, "macos ios-simulator\n"))
        self.assertEqual(self.read("sources"), (0, "0a1b\n"))
        self.assertEqual(self.read("ink"), (0, "\n"))

    def test_a_missing_record_or_key_fails(self):
        self.assertEqual(self.read("platforms"), (1, ""))
        self.write("sources=0a1b\n")
        self.assertEqual(self.read("platforms"), (1, ""))
        self.assertEqual(self.read(), (2, ""))


if __name__ == "__main__":
    unittest.main()
