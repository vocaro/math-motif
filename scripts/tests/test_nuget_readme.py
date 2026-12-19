"""The Windows section also ships outside the repository as the NuGet README."""
from pathlib import Path
import re
import sys
import unittest
from urllib.parse import urlsplit

from queuekeeper import docs

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import nuget_readme  # noqa: E402


class NuGetReadmeTests(unittest.TestCase):
    def test_missing_or_empty_section_fails_packaging(self):
        for guide in ("## Apple\nText", "## Windows\n\n## Next\nText"):
            with self.assertRaises(ValueError):
                nuget_readme.render(guide)

    def test_only_windows_is_included_and_examples_are_preserved(self):
        guide = """## Apple
Skip this.
## Windows
### Installing
```text
## Example
[example](#literal)
```
## Next
Skip this too.
"""
        self.assertEqual(nuget_readme.render(guide), """# MathML Motif for Windows

## Installing
```text
## Example
[example](#literal)
```
""")

    def test_published_links_resolve_to_their_sections(self):
        readme = nuget_readme.render(nuget_readme.GUIDE.read_text(encoding="utf-8"))
        self.assertIn("dotnet add package MathMLMotif", readme)
        self.assertIn("```csharp", readme)
        self.assertIn(nuget_readme.GUIDE_URL + "#fonts", readme)
        root = nuget_readme.GUIDE.parents[1]
        for link in re.findall(r"\]\(([^)]+)\)", readme):
            with self.subTest(link=link):
                url = urlsplit(link)
                self.assertEqual(url.scheme, "https")
                self.assertTrue(url.netloc)
                match = re.match(r"/vocaro/mathml-motif/(blob|tree)/main/(.+)", url.path)
                if match:
                    target = root / match[2]
                    self.assertTrue(target.is_file() if match[1] == "blob" else target.is_dir())
                    if url.fragment:
                        self.assertIn(url.fragment, docs.anchors(target.read_text(encoding="utf-8")))
