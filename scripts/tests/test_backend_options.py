import os
from pathlib import Path
import subprocess
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "backend-options.sh"


class BackendOptionsTests(unittest.TestCase):
    def select(self, value=None):
        environment = dict(os.environ)
        environment.pop("MATHML_MOTIF_ENCODINGS", None)
        if value is not None:
            environment["MATHML_MOTIF_ENCODINGS"] = value
        return subprocess.run(["bash", "-c", 'source "$1"; echo "$mathml_encoding_backend ${mathml_cargo_backend_features[*]}"',
                               "backend-options", str(SCRIPT)], env=environment, capture_output=True, text=True)

    def test_default_and_native_omit_the_rust_feature(self):
        for value in (None, "auto", "native"):
            with self.subTest(value=value):
                result = self.select(value)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.strip(), "native")

    def test_rust_selects_the_cargo_feature(self):
        result = self.select("rust")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust --features encodings")

    def test_invalid_selection_fails(self):
        result = self.select("unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATHML_MOTIF_ENCODINGS", result.stderr)


if __name__ == "__main__":
    unittest.main()
