import os
from pathlib import Path
import subprocess
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "backend-options.sh"


class BackendOptionsTests(unittest.TestCase):
    def select(self, value=None, graphemes=None, bidi=None, platform="", xml=None, ink=None, input_formats=None):
        environment = dict(os.environ)
        environment.pop("MATH_MOTIF_ENCODINGS", None)
        environment.pop("MATH_MOTIF_GRAPHEMES", None)
        environment.pop("MATH_MOTIF_BIDI", None)
        environment.pop("MATH_MOTIF_XML", None)
        environment.pop("MATH_MOTIF_INK", None)
        environment.pop("MATH_MOTIF_INPUT_FORMATS", None)
        if value is not None:
            environment["MATH_MOTIF_ENCODINGS"] = value
        if graphemes is not None:
            environment["MATH_MOTIF_GRAPHEMES"] = graphemes
        if bidi is not None:
            environment["MATH_MOTIF_BIDI"] = bidi
        if xml is not None:
            environment["MATH_MOTIF_XML"] = xml
        if ink is not None:
            environment["MATH_MOTIF_INK"] = ink
        if input_formats is not None:
            environment["MATH_MOTIF_INPUT_FORMATS"] = input_formats
        return subprocess.run(["bash", "-c", 'source "$1" "$2"; echo "$mathml_encoding_backend $mathml_grapheme_backend ${mathml_cargo_backend_features[*]}"',
                               "backend-options", str(SCRIPT), platform], env=environment, capture_output=True, text=True)

    def test_default_and_native_omit_the_rust_feature(self):
        for value in (None, "auto", "native"):
            with self.subTest(value=value):
                result = self.select(value)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes,rust-bidi --features rust-xml --features latex")

    def test_rust_selects_the_cargo_feature(self):
        result = self.select("rust")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust rust --features rust-graphemes,rust-bidi --features rust-xml --features latex --features encodings")

    def test_native_graphemes_preserve_the_encoding_selection(self):
        result = self.select("rust", "native")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust native --features native-graphemes,rust-bidi --features rust-xml --features latex --features encodings")

    def test_android_uses_the_native_bidi_default(self):
        result = self.select(platform="android")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes,native-bidi --features rust-xml --features latex")
        result = self.select(bidi="rust", platform="android")
        self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes,rust-bidi --features rust-xml --features latex")

    def test_native_bidi_selection(self):
        result = self.select(bidi="native")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes,native-bidi --features rust-xml --features latex")

    def test_native_xml_selection(self):
        result = self.select(xml="native")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes,rust-bidi --features native-xml --features latex")

    def test_native_ink_selection(self):
        result = self.select(ink="native")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes,rust-bidi --features rust-xml --features latex --features native-ink")

    def test_apple_and_windows_use_the_native_xml_and_ink_defaults(self):
        for platform in ("apple", "windows"):
            with self.subTest(platform=platform):
                result = self.select(platform=platform)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.strip(), "native rust --features rust-graphemes,rust-bidi --features native-xml --features latex --features native-ink")
                result = self.select("rust", "rust", "rust", platform=platform, xml="rust", ink="rust")
                self.assertEqual(result.stdout.strip(), "rust rust --features rust-graphemes,rust-bidi --features rust-xml --features latex --features encodings")

    def test_mathml_only_omits_latex(self):
        result = self.select("rust", xml="native", input_formats="mathml")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "rust rust --features rust-graphemes,rust-bidi --features native-xml --features encodings")

    def test_latex_only_omits_xml_and_encodings(self):
        result = self.select("rust", xml="native", input_formats="latex")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout.strip(), "none rust --features rust-graphemes,rust-bidi --features latex")

    def test_explicit_both_matches_the_default(self):
        self.assertEqual(self.select(input_formats="both").stdout, self.select().stdout)

    def test_invalid_selection_fails(self):
        result = self.select("unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_ENCODINGS", result.stderr)
        result = self.select(graphemes="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_GRAPHEMES", result.stderr)
        result = self.select(bidi="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_BIDI", result.stderr)
        result = self.select(xml="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_XML", result.stderr)
        result = self.select(ink="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_INK", result.stderr)
        result = self.select(input_formats="unknown")
        self.assertEqual(result.returncode, 2)
        self.assertIn("MATH_MOTIF_INPUT_FORMATS", result.stderr)


if __name__ == "__main__":
    unittest.main()
