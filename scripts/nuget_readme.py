"""Build the NuGet README from the Windows section of the user guide."""
from pathlib import Path
import re
import sys
from urllib.parse import urljoin

GUIDE = Path(__file__).resolve().parents[1] / "doc/user-guide.md"
GUIDE_URL = "https://github.com/vocaro/mathml-motif/blob/main/doc/user-guide.md"


def render(guide):
    lines = []
    windows = False
    in_code = False
    for line in guide.splitlines():
        if line.startswith("```"):
            in_code = not in_code
        if not in_code and line.startswith(("# ", "## ")):
            if windows:
                break
            windows = line == "## Windows"
            continue
        if windows:
            if not in_code:
                # Promote subheadings and make guide links work outside the repository.
                line = re.sub(r"^#(?=##+ )", "", line)
                line = re.sub(r"\]\(([^)]+)\)", lambda m: "](" + urljoin(GUIDE_URL, m[1]) + ")", line)
            lines.append(line)
    body = "\n".join(lines).strip()
    if not body:
        raise ValueError(f"Missing or empty '## Windows' section in {GUIDE}")
    return "# MathML Motif for Windows\n\n" + body + "\n"


if __name__ == "__main__":
    readme = render(GUIDE.read_text(encoding="utf-8"))
    output = Path(sys.argv[1])
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(readme, encoding="utf-8")
