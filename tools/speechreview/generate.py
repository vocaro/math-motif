#!/usr/bin/env python3
"""Regenerate the native-speaker review packet from the current library (macOS + Xcode)."""
import base64
import html
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from collect import package_reviews

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / ".build" / "speech-review"
LANGUAGES = {"en": "English", "fr": "French", "de": "German", "es": "Spanish", "it": "Italian"}


def language_packet(cases, readings, language, revision, fingerprint):
    """A single self-contained file for one reviewer, with context hidden until requested."""
    language_name = LANGUAGES[language]
    selected = [case for case in cases if language in case["languages"]]
    document = [
        '<!doctype html>\n<html lang="en"><head><meta charset="utf-8">',
        '<meta name="viewport" content="width=device-width, initial-scale=1">',
        f'<title>Math Motif · {language_name} spoken-math review</title>',
        '<style>body{font:1.1rem/1.5 system-ui,sans-serif;max-width:48rem;margin:2rem auto;padding:0 1rem}',
        'article{border-top:1px solid #888;margin:2rem 0;padding:1rem 0}summary{cursor:pointer}',
        'img{max-width:100%;height:auto}pre{white-space:pre-wrap;overflow-wrap:anywhere}',
        'p.reading{font-size:1.25em;white-space:pre-wrap}</style></head><body>',
        f'<h1>Math Motif · {language_name} spoken-math review</h1>',
        f'<p>{len(selected)} cases. Readings generated at revision <code>{revision}</code>.</p>',
        f'<p>Library fingerprint (SHA-256): <code>{fingerprint}</code>.</p>',
        '<p>These are the library’s current readings awaiting human review. Choose the cases you can review. ',
        'First read the localized utterance or listen to it through a screen reader. ',
        'Record what you understood before expanding the context, then compare it with the intended structure. ',
        'Assess mathematical terminology, expression boundaries and regional teaching conventions. ',
        'Keep literal author text and describe the presentation without inferring an arithmetic operation. ',
        'Send the maintainers the response template below, including the exact case IDs reviewed.</p>',
        '<h2>Cases</h2>',
    ]
    for case in selected:
        case_id = case["id"]
        document.extend([
            f'<article id="{case_id}"><h3>{case_id}</h3>',
            f'<p class="reading" lang="{language}">{html.escape(readings[case_id][language])}</p>',
            '<details><summary>Reveal intended structure and review question</summary>',
            f'<h4>{html.escape(case["title"])}</h4>',
            f'<p>{html.escape(case["intent"])}</p>',
            f'<p><strong>Review question.</strong> {html.escape(case["question"])}</p>',
        ])
        if case["image"]:
            png = base64.b64encode((OUTPUT / "images" / f"{case_id}.png").read_bytes()).decode("ascii")
            document.append(f'<img alt="{html.escape(case["alt"])}" src="data:image/png;base64,{png}">')
        document.extend([f'<pre><code>{html.escape(case["markup"])}</code></pre>', '</details></article>'])
    document.extend([
        '<h2>Response template</h2><p>Copy and complete the following. A partial review is useful. ',
        'Group accepted cases only if you list every case ID. Please keep listening findings separate.</p>',
        f'<pre>Language: {language_name}\nRegion or teaching convention:\n',
        'Reviewer attribution (name/handle, or agreed anonymous attribution):\n',
        'Relevant experience (native speaker, math teaching, screen-reader use, etc.):\n',
        f'Revision: {revision}\nLibrary fingerprint: {fingerprint}\nCase IDs reviewed:\n',
        '\nRepeat for each case or explicitly listed group of accepted cases:\n',
        '  Case ID(s):\n  Verdict: accept / revise / unclear / not reviewed\n',
        '  What I understood from the current reading:\n',
        '  Complete suggested replacement (if revise):\n',
        '  Reason, ambiguity, and any regional alternatives:\n',
        '\nStill unreviewed or unresolved:\n',
        '\nOptional listening/user QA (separate from the wording verdict):\n',
        '  Platform/OS, application or screen reader, voice and locale, speaking rate:\n',
        '  Case IDs heard and observed pronunciation/pause/navigation problems:</pre>',
        '</body></html>\n',
    ])
    (OUTPUT / f"review-{language}.html").write_text("\n".join(document), encoding="utf-8")


def generate():
    cases_path = Path(__file__).with_name("cases.json")
    cases = json.loads(cases_path.read_text())
    assert len({case["id"] for case in cases}) == len(cases)
    assert all(case["id"].isalnum() for case in cases)
    (OUTPUT / "images").mkdir(parents=True, exist_ok=True)
    subprocess.run([ROOT / "scripts/build-rust-core.sh", "macos"], check=True)
    apple = ROOT / "src/bindings/apple"
    core = apple / "generated/CMathMotif.xcframework/macos-arm64"
    sources = sorted((apple / "Sources/MathMotif").rglob("*.swift"))
    source_hash = hashlib.sha256()
    for source in [*sources, apple / "generated/built-from"]:
        source_hash.update(str(source.relative_to(ROOT)).encode() + b"\0" + source.read_bytes())
    with tempfile.TemporaryDirectory(prefix="mathml-speech-review-") as directory:
        scratch = Path(directory)
        binary = scratch / "readings"
        subprocess.run(["xcrun", "swiftc", "-module-name", "MathMotif", "-module-cache-path",
                        str(scratch / "modules"), "-I", str(core / "Headers/CMathMotif"),
                        "-L", str(core), "-lmath_motif", *map(str, sources),
                        str(Path(__file__).with_name("readings.swift")), "-o", str(binary)], check=True)
        subprocess.run([str(binary), str(cases_path), str(OUTPUT)], check=True)
    readings = json.loads((OUTPUT / "readings.json").read_text())
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    fingerprint = source_hash.hexdigest()
    for language in LANGUAGES:
        language_packet(cases, readings, language, revision, fingerprint)
    package_reviews(OUTPUT, cases, LANGUAGES, revision, fingerprint)
    result = ["<!-- Generated by tools/speechreview/generate.py; edit cases.json or introduction.md. -->\n",
              Path(__file__).with_name("introduction.md").read_text(),
              f"\n## Example snapshot\n\nReadings and images generated from the checkout at revision `{revision}`. "
              "They are actual implementation output, not proposed corrections or human approvals. "
              "No audio or voice validation is included.\n\n",
              f"Library fingerprint (SHA-256): `{fingerprint}`. This covers the Swift sources and the "
              "Rust core build record, including local changes.\n\n",
              "The examples below retain the implementation's exact text, including punctuation, capitalization "
              "and literal author tokens. A formula image shows the current MathMotif rendering; "
              "it is context for the language review, not an independent rendering oracle.\n\n",
              "## Individual review files\n\nThe following self-contained HTML files can be sent directly to reviewers. "
              "Each contains one language with readings before the concealed context, embedded images, and a feedback template. "
              "No repository or other files are needed to open them in a browser.\n\n" +
              "\n".join(f"- [{name}](review-{language}.html) · [shareable archive](review-{language}.zip)" for language, name in LANGUAGES.items()) + "\n\n",
              "| Group | Cases | Review focus |\n| --- | --- | --- |\n"]
    groups = dict.fromkeys(case["group"] for case in cases)
    for group in groups:
        members = [case for case in cases if case["group"] == group]
        result.append(f"| [{group}](#{members[0]['anchor']}) | " + ", ".join(case["id"] for case in members) + " | " + members[0]["focus"] + " |\n")
    for group in groups:
        members = [case for case in cases if case["group"] == group]
        result.append(f"\n## {group}\n\n<a id=\"{members[0]['anchor']}\"></a>\n\n")
        for case in members:
            result.append(f"### {case['id']}\n\n")
            for language in case["languages"]:
                # HTML-escape author text so it cannot turn into Markdown/HTML markup.
                result.append(f"**{LANGUAGES[language]} (`{language}`)**\n\n> " + html.escape(readings[case["id"]][language], quote=False) + "\n\n")
            result.append("<details>\n<summary>Reveal intended structure, rendered context and MathML</summary>\n\n" + case["title"] + "\n\n" + case["intent"] + "\n\n**Review:** " + case["question"] + "\n\n")
            if case["image"]:
                result.append(f"![{case['id']}: {case['alt']}](images/{case['id']}.png)\n\n")
            result.append("```xml\n" + case["markup"] + "\n```\n\n</details>\n\n")
    (OUTPUT / "README.md").write_text("".join(result).rstrip() + "\n")


if __name__ == "__main__":
    generate()
