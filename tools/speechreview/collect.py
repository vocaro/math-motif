#!/usr/bin/env python3
"""Create portable review packets and check returned structured responses."""
import argparse
from collections import Counter
import json
from pathlib import Path
import zipfile

VERDICTS = ("accept", "revise", "unclear", "not reviewed")


def response_template(case_ids, language, revision, fingerprint):
    return {
        "language": language,
        "revision": revision,
        "fingerprint": fingerprint,
        "reviewer": {"attribution": "", "region_or_convention": "", "experience": "", "consent_to_share": False},
        "cases": {case_id: {"verdict": "not reviewed", "understood": "", "replacement": "", "reason": ""}
                  for case_id in case_ids},
        "listening_findings": "",
    }


def package_reviews(output, cases, languages, revision, fingerprint):
    """One archive per language with no dependency on this checkout or other files."""
    for language, language_name in languages.items():
        case_ids = [case["id"] for case in cases if language in case["languages"]]
        template = response_template(case_ids, language, revision, fingerprint)
        instructions = f"""# Math Motif · {language_name} spoken-math review

Open `review-{language}.html` in a browser. Read or listen to the utterances before
revealing the context; follow the review instructions inside. You can review as
many or as few cases as you have time for.

Return the plain-text response template from the HTML packet, or edit the optional
`response-{language}.json` form in a text editor. In the JSON form, fill in the
reviewer details and set `consent_to_share` to `true` only if you agree to share
those details and your review with the maintainers. You may use an agreed
anonymous attribution. Keep unused cases marked `not reviewed`. For a `revise`
verdict, include the complete replacement and a reason. Explain what you heard
before looking at the context. Record listening or voice observations separately.

Please send the completed response back to the person who supplied this packet.
The readings are generated library output awaiting human review.
"""
        with zipfile.ZipFile(output / f"review-{language}.zip", "w", zipfile.ZIP_DEFLATED) as archive:
            archive.write(output / f"review-{language}.html", f"review-{language}.html")
            archive.writestr("README.md", instructions)
            archive.writestr(f"response-{language}.json", json.dumps(template, ensure_ascii=False, indent=2) + "\n")
        (output / f"response-{language}.json").write_text(json.dumps(template, ensure_ascii=False, indent=2) + "\n")


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def check_response(response, template):
    """Check the submission's structure and snapshot association, not the verdicts."""
    if not isinstance(response, dict):
        raise ValueError("expected a JSON response object")
    for key in ("language", "revision", "fingerprint"):
        if response.get(key) != template[key]:
            raise ValueError(f"{key} does not match the review packet")
    reviewer = response.get("reviewer")
    if not isinstance(reviewer, dict) or reviewer.get("consent_to_share") is not True:
        raise ValueError("reviewer consent to share is required")
    for field in ("attribution", "region_or_convention", "experience"):
        if not nonempty(reviewer.get(field)):
            raise ValueError(f"reviewer {field} is required")
    cases = response.get("cases")
    if not isinstance(cases, dict) or cases.keys() != template["cases"].keys():
        raise ValueError("case IDs must match the packet; mark unused cases not reviewed")
    counts = Counter()
    for case_id, record in cases.items():
        if not isinstance(record, dict) or record.get("verdict") not in VERDICTS:
            raise ValueError(f"{case_id}: unrecognized verdict")
        verdict = record["verdict"]
        if verdict == "revise" and not all(nonempty(record.get(field)) for field in ("replacement", "reason")):
            raise ValueError(f"{case_id}: a revision requires the complete replacement and reason")
        if verdict != "not reviewed" and not nonempty(record.get("understood")):
            raise ValueError(f"{case_id}: describe what you understood before seeing context")
        if verdict == "unclear" and not nonempty(record.get("reason")):
            raise ValueError(f"{case_id}: describe the ambiguity")
        counts[verdict] += 1
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("template", type=Path, help="original response JSON from the generated packet")
    parser.add_argument("responses", type=Path, nargs="+", help="completed responses for that language and snapshot")
    args = parser.parse_args()
    template = json.loads(args.template.read_text(encoding="utf-8"))
    for path in args.responses:
        try:
            response = json.loads(path.read_text(encoding="utf-8"))
            counts = check_response(response, template)
        except (OSError, ValueError) as error:
            parser.exit(1, f"{path}: {error}\n")
        print(f"{path.name}: structure checked; submitted verdicts: " + ", ".join(f"{v}={counts[v]}" for v in VERDICTS))
    print("These checks do not establish reviewer identity, linguistic approval, or the validity of any verdict.")


if __name__ == "__main__":
    main()
