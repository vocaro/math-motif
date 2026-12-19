import os
from pathlib import Path
import subprocess
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "backend-options.sh"


class BackendOptionsTests(unittest.TestCase):
    def select(self, value=None, graphemes=None, ink=None):
        environment = dict(os.environ)
        environment.pop("MATHML_MOTIF_ENCODINGS", None)
        environment.pop("MATHML_MOTIF_GRAPHEMES", None)
        environment.pop("MATHML_MOTIF_INK", None)
        if value is not None:
            environment["MATHML_MOTIF_ENCODINGS"] = value
        if graphemes is not None:
            environment["MATHML_MOTIF_GRAPHEMES"] = graphemes
        if ink is not None:
            environment["MATHML_MOTIF_INK"] = ink
        return subprocess.run(["bash", "-c", 'source "$1"; echo "$mathml_encoding_backend $mathml_grapheme_backend ${mathml_cargo_backend_features[*]}"',
                               "backend-options", str(SCRIPT)], env=environment, capture_output=True, text=True)

    def test_default_and_native_omit_the_rust_feature(self):
        for value in (None, "auto", "native"):
            with self.subTest(value=value):
                result = self.select(value)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes")

    def test_rust_selects_the_cargo_feature(self):
        result = self.select("rust")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust rust --features rust-graphemes --features encodings")

    def test_native_graphemes_preserve_the_encoding_selection(self):
        result = self.select("rust", "native")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust native --features native-graphemes --features encodings")

    def test_native_ink_selection(self):
        result = self.select(ink="native")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes --features native-ink")

    def test_invalid_selection_fails(self):
        result = self.select("unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATHML_MOTIF_ENCODINGS", result.stderr)
        result = self.select(graphemes="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATHML_MOTIF_GRAPHEMES", result.stderr)
        result = self.select(ink="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATHML_MOTIF_INK", result.stderr)


if __name__ == "__main__":
    unittest.main()
