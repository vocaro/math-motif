# Native-speaker review packet

This packet supports the human review described in the wording audit: the remaining novel descriptions in English, French, German, Spanish and Italian. **Every language is awaiting human review.** Generated examples and automated checks do not count as linguistic approval.

The [wording audit](../../doc/speech-wording-audit.md#remaining-human-review) already accepts matching upstream rules, locale maps and fixtures as evidence. Review the complete descriptions and joining policies below. Their component accent, symbol, digit, punctuation, ordinal and positional script names do not need a new blanket translation review. If a supported component makes a complete description ambiguous, report that interaction.

## How to review

1. Choose the standalone HTML file for your language from the links below. Open it in a browser and state the region or mathematical teaching convention you know. Review S, C, D, P, Y and B cases; French reviewers also review F cases. Not every Y case is in every language. A partial review is useful: record exactly which case IDs you covered.
2. Read the utterance aloud, or listen through a host voice if available. Before consulting the image or intended structure, paraphrase what you understood. Then compare the input/image and check whether columns, positions, crossouts and expression boundaries are recoverable.
3. Mark each case **accept**, **revise**, **unclear** or **not reviewed**. For a revision, give the complete replacement utterance and explain the ambiguity or regional preference. Do not silently replace literal author text or infer an arithmetic operation from a spatial label.
4. Return the response template below to the maintainer who provided the packet. Alternatively, use the optional JSON response form in the shareable archive, including the reviewer's consent to share. Translation review and listening/user findings are recorded separately; listening is useful QA, not a gate on sourced vocabulary.

Column numbers are logical coordinates, not digit values: zero is the alignment reference, negative numbers lie to its left, and numbers increase to the right. A carry annotation's crossout applies to the associated column digit, even when the annotation sits beside it. MathML uses the same carry element for carries and borrows; the engine describes both and does not guess which arithmetic operation was intended. Division frames describe presentation, not a calculation method or correctness. See the [speech guide](../../doc/user-guide.md#spoken-readings).

## Review checklist

- [ ] **Stacks (S):** one/multiple row introductions and endings sound natural; negative/zero/positive column coordinates cannot be mistaken for values; left/center/right/decimal alignment is clear; shifts, blank cells, full-width lines and inclusive endpoints are recoverable.
- [ ] **Carries (C):** the combined carry/borrow category is appropriate in the reviewer's region; all eight locations are relative to the column digit; every strike direction is distinct; combined strikes and child overrides are understandable; the struck digit is not mistaken for the annotation. In German, line/strike descriptions remain distinct from a prime reading.
- [ ] **Division (D):** all ten frame descriptions communicate the divisor and result placement; full/medium/short right vertical lines remain distinct; zero/one/multiple working rows and their ending are clear; operand labels and shared columns do not imply extra arithmetic meaning.
- [ ] **Scope (P):** all four compound-script endings delimit their expressions; nested scripts close before the next outer partner; compound/nested root indices are separable from the radicand; lower then upper accents remain associated with the intended base.
- [ ] **French joining (F, French only):** assess letter-name conventions and arbitrary author text in root and limit phrases, including vowel letters, consonant letters with vowel-initial names, accented/capitalized tokens, mute/aspirated h and the sourced disjunctive-word controls. Recommend any needed explicit joining or pronunciation policy; ordinary word elision is sourced.
- [ ] **Symbols, accents and primes (Y):** each name is the one a listener expects for the sign in that place; an arrow over a base is not taken for an operator after it; a prime is not taken for part of the subscript or for a power.
- [ ] **Labels, binomials and strikes (B):** a label after an equation is heard as its number and not as part of it; a binomial coefficient has the reading taught in the reviewer's region; what is above what in a stack without a line is clear; the endings say which part is squared, divided or struck out.
- [ ] **Equations, cases, boxes and what is over a base (E):** the lines, cases and conditions are heard as such; the endings say where a box, the cases, the conditions and a quantity end; what is over a base and what is under it are told apart.
- [ ] Record acceptable regional alternatives and unresolved cases rather than declaring universal approval.

## Response template

Copy this into your response. Report the reviewed language and case coverage, and any unresolved findings, so that a whole scope item is not marked reviewed on partial coverage.

```text
Language and region/teaching convention:
Reviewer attribution (name/handle, or agreed anonymous attribution):
Relevant experience (native speaker, math teaching, screen-reader use, etc.):
Packet/library revision:
Case IDs reviewed:

Repeat for each case or explicitly listed group of accepted cases:
  Case ID(s):
  Verdict: accept / revise / unclear / not reviewed
  What I understood from the current reading:
  Complete suggested replacement (if revise):
  Reason, ambiguity, and any regional alternatives:

Still unreviewed or unresolved:

Optional listening/user QA (separate from the wording verdict):
  Platform/OS, application or screen reader, voice and locale, speaking rate:
  Case IDs heard and observed pronunciation/pause/navigation problems:
```

## Maintainer completion checklist

- [ ] Record case-level findings and attribution for each of en/fr/de/es/it; F cases need French review only.
- [ ] Resolve proposed corrections, documenting regional choices and any still-unreviewed coverage.
- [ ] Apply accepted changes to vocabulary/joining policy and independent parsed regression expectations.
- [ ] Re-run the relevant structural, multiscript, wording and bounds tests when code changes. Preserve source order, selected-child behavior, coordinate semantics and traversal budgets.
- [ ] Regenerate this snapshot after wording changes, update the audit with actual human evidence, and retain any outstanding language/region or voice limitations. No review has occurred merely because this checklist or the examples were generated.

## Regenerating the examples

Follow the [Apple setup instructions](../../doc/developer-guide.md#apple-builds) first. On a Mac with STIX Two Math installed, run this from the repository root.

```sh
qk admit --here -- python3 tools/speechreview/generate.py
```

The generator builds the macOS Rust core, compiles the Swift library sources, parses [`cases.json`](../../tools/speechreview/cases.json), and writes this packet, exact locale [`readings.json`](readings.json), one self-contained `review-<language>.html` file and shareable ZIP archive per language, and rendered PNG examples under `.build/speech-review/`. Edit [`introduction.md`](../../tools/speechreview/introduction.md) for review instructions or `cases.json` for example inputs/prompts, then regenerate. Example IDs stay stable so feedback remains attributable across revisions. The snapshot revision identifies library code, not a claim that uncommitted vocabulary changes have been reviewed.
