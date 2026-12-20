import copy
import json
from pathlib import Path
import tempfile
import sys
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "speechreview"))
from collect import check_response, package_reviews, response_template  # noqa: E402


class ReviewCollectionTests(unittest.TestCase):
    def setUp(self):
        self.template = response_template(["S01", "F02"], "fr", "revision", "fingerprint")
        self.response = copy.deepcopy(self.template)
        self.response["reviewer"] = {"attribution": "Anonymous as agreed", "region_or_convention": "France",
                                     "experience": "Test fixture", "consent_to_share": True}
        self.response["cases"]["S01"] = {"verdict": "accept", "understood": "Example only"}

    def test_partial_review(self):
        self.assertEqual(check_response(self.response, self.template), {"accept": 1, "not reviewed": 1})

    def test_snapshot_locale_and_case_identity(self):
        with self.assertRaisesRegex(ValueError, "JSON response object"):
            check_response([], self.template)
        for key in ("revision", "fingerprint", "language"):
            response = copy.deepcopy(self.response)
            response[key] = "another"
            with self.assertRaisesRegex(ValueError, key):
                check_response(response, self.template)
        del self.response["cases"]["F02"]
        with self.assertRaisesRegex(ValueError, "case IDs"):
            check_response(self.response, self.template)

    def test_reviewer_consent_and_revision_fields(self):
        self.response["reviewer"]["consent_to_share"] = False
        with self.assertRaisesRegex(ValueError, "consent"):
            check_response(self.response, self.template)
        self.response["reviewer"]["consent_to_share"] = True
        self.response["cases"]["S01"]["verdict"] = "revise"
        with self.assertRaisesRegex(ValueError, "replacement"):
            check_response(self.response, self.template)
        self.response["cases"]["S01"].update(replacement="Example replacement", reason="Example reason")
        self.assertEqual(check_response(self.response, self.template)["revise"], 1)

    def test_archives_are_standalone_and_restricted_to_locale(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)
            (output / "review-fr.html").write_text("<html>review</html>")
            package_reviews(output, [{"id": "S01", "languages": ["fr"]}, {"id": "S02", "languages": ["en"]}],
                            {"fr": "French"}, "revision", "fingerprint")
            with zipfile.ZipFile(output / "review-fr.zip") as archive:
                self.assertIsNone(archive.testzip())
                self.assertEqual(set(archive.namelist()), {"review-fr.html", "README.md", "response-fr.json"})
                self.assertEqual(archive.read("review-fr.html"), b"<html>review</html>")
                template = json.loads(archive.read("response-fr.json"))
            self.assertEqual(set(template["cases"]), {"S01"})
            self.assertFalse(template["reviewer"]["consent_to_share"])
            self.assertEqual(template["cases"]["S01"]["verdict"], "not reviewed")


if __name__ == "__main__":
    unittest.main()
