"""Keep the registry crate's bundled licenses aligned with the repository."""
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


class RustCrateLicensesTests(unittest.TestCase):
    def test_crate_contains_the_project_and_third_party_licenses(self):
        crate = ROOT / "src/core"
        self.assertEqual((crate / "LICENSE").read_bytes(), (ROOT / "LICENSE").read_bytes())
        source = ROOT / "doc/licenses"
        bundled = crate / "licenses"
        self.assertEqual(sorted(path.name for path in bundled.iterdir()),
                         sorted(path.name for path in source.iterdir()))
        for notice in source.iterdir():
            with self.subTest(notice=notice.name):
                self.assertEqual((bundled / notice.name).read_bytes(), notice.read_bytes())
