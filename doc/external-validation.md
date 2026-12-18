# External MathML validation

The harness checks selected standards cases, font data, and real-world inputs.

## Pinned standards subset

[`ExternalFixtures/manifest.json`](../Tests/MathMLMotifTests/ExternalFixtures/manifest.json)
contains **81 individual numeric assertions from five WPT files**, at revision
`38d608e1005d6d7f0fecefb3b7b14109ab3c3b1d`. Cases cover fraction/stack parameters,
script shifts/gaps, under/over limits, and radical parameters. This is a count of assertions,
not 81 distinct upstream HTML documents.

[`supplemental.json`](../Tests/MathMLMotifTests/ExternalFixtures/supplemental.json)
adds eight checks from two more WPT files at that revision: six grouping-operator
spacing cases and two table-cell `mrow` equivalences. The original Ahem font is included
unchanged for operator measurements. Source markup, hashes and transformations are
recorded separately from the 81-case numeric manifest. These checks run in the same
`ExternalValidationTests` class; set `MATHML_EXTERNAL_SUPPLEMENT_REPORT` to export their
measurements. Their expectations are upstream geometry assertions, not library baselines.

Each case carries its upstream provenance (file, revision and test identifier), and the original upstream HTML files and BSD license are included. Thirty-six
purpose-built fonts are repackaged from WOFF as sfnt using fontTools, with unchanged MATH bytes
and glyph metrics, and recorded with their PostScript names. No STIX font is distributed.

CSS backgrounds become MathML `mathbackground`; CSS `mspace {font-size:10px}` becomes
`mathsize="10px"`. These measured rectangles have the same geometric meaning as the upstream
DOM boxes. The two measured backgrounds are red and blue. For measurements the library's
foreground glyphs/rules are drawn transparently in an extra pass; the ordinary opaque draw still
supplies bounds checks and gallery images.

Coordinates in reports are points/CSS pixels, relative to the baseline, with **y down**.
This requires negating CoreGraphics y-up top/bottom coordinates. The 1-point upstream tolerance
is retained; it exceeds the 0.25-point raster quantization.

The manifest records specific exclusion policies for CSS/DOM integration,
MathKernInfo, unary/lone operators, delimiter sizing, and stretchy-arrow labels. MathKernInfo
now has synthetic reader and independent placement tests in `MathKernTests`; the pinned WPT
subset has not yet been extended to import its kerning cases. The latter
choices remain documented in [markup.md](markup.md) and tested by the existing operator/script
suite. One symbolic radical-width assertion awaits a separate reviewed port. This subset does
not enumerate every unselected WPT test;
its exclusion records say what was left out and why, and are not a claim of full WPT coverage. Table spans are covered by the native
`TableSpanTests`; no upstream span test is included in this pinned numeric subset.

The eight limit-placement discrepancies once recorded there (inline large operators)
now pass their unchanged upstream expectations. `reviewed-outcomes.json` is currently empty.
A future known discrepancy lives there with its classification and observed value; the record never
replaces the upstream expectation, and a strict run still fails against it.
Set `MATHML_STRICT_EXTERNAL=1` to fail against the original expectation.

## Batch rendering and reference gallery

Run from the repository root on supported macOS/Xcode:

```sh
swift run MathMLExternalRender \
  Tests/MathMLMotifTests/ExternalFixtures/manifest.json external-validation-output
```

The renderer exports PNGs and `mathmlmotif.json`: root width/ascent/descent, rows, unbreakable
width, ink bounds by color, measured background rectangles, readings, clipping observations,
registered font identity, platform, a hash of the input manifest, and the actual baseline origin
in each PNG's pixel coordinates. Per-case errors, the batch raster budget and the distinct
measurements are kept separate: ink bounds, advances and reference boxes are different quantities,
and an oversized image is rejected by the batch raster budget rather than drawn.

The reference adapter uses pinned Playwright **1.62.1**, including its pinned browser revisions.
Install Node 20+ and pnpm, then:

```sh
cd tools/externalvalidation
pnpm install --frozen-lockfile
pnpm exec playwright install chromium
cd ../..
node tools/externalvalidation/references.cjs \
  Tests/MathMLMotifTests/ExternalFixtures/manifest.json external-validation-output chromium
```

Use `firefox` or `webkit` as the final argument after installing those Playwright engines.
Only Chromium has been executed for the initial report; these engine adapters are available
but are not claims of equivalent support. The tool loads every fixture font explicitly before measuring, parses input as XML into an isolated
DOM, and reports anything the adapter cannot reproduce as a per-case reference error rather than a
library failure; its allowlist admits only MathML
presentation elements and attributes.

Use a Python 3.14 virtual environment for the gallery, which imports the shared toolkit.

```sh
python3.14 -m venv /tmp/mathml-validation-venv
/tmp/mathml-validation-venv/bin/pip install -r tools/externalvalidation/requirements.txt
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/gallery.py \
  Tests/MathMLMotifTests/ExternalFixtures/manifest.json external-validation-output
```

Open `external-validation-output/index.html`. It is a standalone gallery with source markup,
engine metadata, side-by-side images, baseline-aligned overlays, absolute RGB difference maps,
outcome filtering, and numeric discrepancies. `comparison.json` groups results by feature and
includes exclusions, errors and issue links. Clipped results and changed/newly passing known
discrepancies require review; a failed reference assertion is categorized as an unsuitable
reference/test. The shared report rules also cover report validation and how geometry and
pixels decide outcomes.

For arbitrary inputs the renderer accepts a manifest with `cases` containing safe unique `id`,
standalone `markup`, optional `fontSize` (default 20), and optional `maximumWidth`.
Sizes and width constraints must be finite and positive; invalid values are reported per case.
An optional `images` object gives an `mglyph`'s image by its `src`: `width` and `height` in points,
and optionally a `color` (`red`, `blue`, `gray` or `transparent`) it is filled with,
`stretchDirection`, `italicCorrection` and `topAccentAttachment`. Without it, every `mglyph` shows its `alt` text.
An optional `fonts` array supplies local paths, PostScript names and SHA-256 hashes. Corpus
cases without registered fonts use system STIX Two Math. The browser adapter reports cases with
`maximumWidth` constraints as unsupported references; matching browser line breaking requires
separate implementation and review.

## Independently decoded font data

`stix-fonttools.json` records fontTools **4.63.0** expectations for the installed STIX Two Math:
all 56 constants, coverage-keyed italic/accent values, minimum connector overlap, variants,
assemblies, and glyph IDs. The Rust core's `tests/face.rs` queries every glyph, including absent coverage entries.
Lengths in constants are em units; percentages remain percentages; glyph measurements remain
font design units. This static-font oracle checks unadjusted metrics only. It is decoded by
fontTools, not by the library, and bound to the hash of the installed font table, so a different
system font skips visibly instead of being compared with another font's values. MathKernInfo and Device/VariationIndex records
have independent synthetic byte and point-placement expectations in
the Rust core's `tests/math_kern.rs`, `tests/math_adjustment.rs` and `tests/math_variation.rs`, including a
generated variable-font fixture. The original CC0 fixture can be regenerated
with fontTools 4.63.0 using `python3 tools/mathvariation/generate_font.py`; its SHA-256 is
`b54cfe1902fd9cfe82d7280b0bd4bbd918326c18d07ec04567c7d23a91f1905e`.
Its invariant rectangular outline and independent MATH/GDEF records establish a 4-point axis
at the default and a 10-point axis at weight 650 (20-point font size), after `avar` remaps the
normalized weight 0.5 to 0.75.

The MATH table hash must match the installed font; `MATHML_REQUIRE_FONT_ORACLE=1` makes a
mismatch fail instead of skip. To run against an updated installed font, independently decode it
into a temporary oracle (review changes before updating the pinned JSON):

```sh
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/font_oracle.py \
  /System/Library/Fonts/Supplemental/STIXTwoMath.otf /tmp/stix-oracle.json
MATHML_FONT_ORACLE=/tmp/stix-oracle.json MATHML_REQUIRE_FONT_ORACLE=1 \
  cargo test --manifest-path rust/Cargo.toml --test face
```

## Real-world corpus

### Bundled corpora

`ExternalCorpusTests` runs offline in the regular suite using two checked-in datasets:

- 100 textbook equations selected from 2,100 distinct formulas in eight OpenStax
  Precalculus 2e modules. The pinned revision `4922e46ebc04326979e19392ccc2384cb8b9076c`
  specifies CC-BY-4.0 in its LICENSE, README and collection metadata. Current upstream
  editions use different terms.
  Sampling uses the existing display/complexity/rare-element strata and seed 52.
- 296 distinct MathML inputs from four SRE Mathspeak files at the project's existing pinned
  Apache-2.0 revision. All 293 valid formulas must render, and the three incomplete script
  pairs must produce their recorded `invalidMarkup("mmultiscripts")` error.

Every valid bundled input checks its hash, finite/bounded dimensions, deterministic layout
and raster ink containment. A bounds rejection or raster-budget exclusion fails the bundled
check. These are robustness checks. Each corpus is pinned by byte count and SHA-256 with its license
recorded, and tests never download anything.
The textbook sample includes 52 inline and 48 display formulas; it covers functions, complex
numbers, logarithms, trigonometric identities, matrices, geometric sequences, limits and derivatives.
The SRE corpus adds nested roots, embellished operators, annotations and tensors. This is
broader structural coverage, not a claim of representative coverage of all mathematical documents.

They are test-target resources, bundled with their full licenses, notices, source license
evidence and per-case provenance. See the
[corpus README](../Tests/MathMLMotifTests/ExternalFixtures/Corpus/README.md) and
[third-party notices](licenses/THIRD_PARTY_NOTICES.md).
`MATHML_CORPUS_REPORT` exports the combined results. `MATHML_CORPUS_MANIFEST` adds a local
manifest to the bundled cases, preserving the external importer/report workflow.

### Modest OpenStax sample

The best-effort follow-up measured **100 sampled equations** from six pinned OpenStax
Calculus CNXML modules. All 100 passed invariants and rendered in native/Chromium engines;
24 pairs received a limited visual review. Some differences between the engines were not adjudicated. This is a single-source calculus sample, not a broad corpus.

The sources and derived corpus retain **CC-BY-NC-SA-4.0**, so they stay outside the repository.
The offline importer checks the six exact source hashes and the license hash and uses seed 52;
display mode is inferred from CNXML equation wrappers only when MathML omits it.

For research validation under the source license, acquire the pinned local inputs:

```sh
python3 - <<'PY'
import json
import urllib.request
from pathlib import Path
pins = json.loads(Path('tools/externalvalidation/openstax-pins.json').read_text())
root = Path('/tmp/mathml-openstax-input'); root.mkdir(exist_ok=True)
base = f'https://raw.githubusercontent.com/{pins["repository"]}/{pins["revision"]}/'
for source in pins['sources'] + [{'file': 'LICENSE', 'path': 'LICENSE'}]:
    raw = urllib.request.urlopen(base + source['path'], timeout=30).read()
    (root / source['file']).write_bytes(raw)
PY
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/import_openstax.py \
  /tmp/mathml-openstax-input /tmp/mathml-openstax-corpus
MATHML_CORPUS_MANIFEST=/tmp/mathml-openstax-corpus/manifest.json \
  MATHML_CORPUS_REPORT=/tmp/openstax-results.json swift test --filter ExternalCorpusTests
swift run MathMLExternalRender /tmp/mathml-openstax-corpus/manifest.json /tmp/openstax-gallery
node tools/externalvalidation/references.cjs \
  /tmp/mathml-openstax-corpus/manifest.json /tmp/openstax-gallery chromium
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/gallery.py \
  /tmp/mathml-openstax-corpus/manifest.json /tmp/openstax-gallery
```

The gallery initially labels all corpus inputs `unreviewed`; review records its dispositions
under the same shared rules. The committed results identify the 24 inspected inputs and
describe the selection policy. Corpus `pass` means only a limited visual review found no
obvious defect; it is not a standards claim.

### Larger ar5iv sample

The [ar5iv April 2024 release](https://sigmathling.kwarc.info/resources/ar5iv-dataset-2024/)
requires its license agreement and download access. **No ar5iv dataset was acquired in this
implementation**, and no 1,000-equation validation result is claimed. Supply a licensed local
subset of its `no_problem` HTML files, or another appropriately licensed HTML+presentation
MathML corpus. The importer does not accept agreements or download data. It expects UTF-8 HTML; other encodings are excluded.

```sh
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/sample_corpus.py \
  /path/to/licensed/html /tmp/mathml-corpus --count 1000 --seed 52 \
  --release ar5iv-04-2024-no_problem --license C-UDA-1.0 \
  --source-url https://sigmathling.kwarc.info/resources/ar5iv-dataset-2024/
MATHML_CORPUS_MANIFEST=/tmp/mathml-corpus/manifest.json \
  MATHML_CORPUS_REPORT=/tmp/corpus-results.json swift test --filter ExternalCorpusTests
swift run MathMLExternalRender /tmp/mathml-corpus/manifest.json /tmp/corpus-gallery
```

Sampling is deterministic from a recorded seed and stratified by inline/display mode, logarithmic node count and rarest element. Each case also
records its original source file, element/attribute usage and complexity.
Token text/annotations are retained. Built-in HTML entities resolve to Unicode; no external
entity loads. The pinned lxml bundles libxml2 2.14; with an
older libxml2 (a different parser can change the text it reports),
only its unknown-tag diagnostic for MathML and HTML5 elements is tolerated. Such a parser
excludes a source that uses an HTML5-only reference or fills its 100-diagnostic log, rather
than sampling markup that could differ. Library parser/resource protections
are unchanged. Input-limit exclusions and shortfalls below the requested sample count are
explicit. Start with a bounded source subset; this importer keeps candidate markup in memory
and does not stream the full 318 GB dataset.

Corpus tests verify each markup hash and check finite/bounded dimensions, determinism, and ink containment when the raster
budget permits. At 2x, they allow one point (the public contract's two device pixels) for
bitmap quantization/smoothing. Robustness success remains `unreviewed` for typography.
Differential comparisons and manual review classify outcomes, input-limit errors included, as a pass, a bug, an intentional difference, an unsupported feature, invalid or out-of-bounds
input, or an unsuitable reference or test.

## Updating fixtures and lanes

Obtain a WPT checkout at the exact manifest revision, including the selected `mathml` sources
and `fonts/math` files. The importer is deliberately restricted to reviewed arithmetic expressions
and rectangle assertions.

```sh
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/import_wpt.py \
  /path/to/pinned/wpt Tests/MathMLMotifTests/ExternalFixtures
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/convert_fonts.py \
  /path/to/pinned/wpt Tests/MathMLMotifTests/ExternalFixtures
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/import_wpt_supplement.py \
  /path/to/pinned/wpt Tests/MathMLMotifTests/ExternalFixtures
/tmp/mathml-validation-venv/bin/python -m unittest discover \
  -s tools/externalvalidation -p test_tools.py
```

The importer and converter reject source/font hash mismatches using `wpt-pins.json`.
Changing the WPT revision and pins is the explicit source review.
Review `reviewed-outcomes.json` independently of imports; a review may change only an entry's
classification, issue reference and observed value, never the expectation.

Run tooling regressions with the pinned dependencies. The optional integration tests exercise
per-case renderer errors and PNG origins; without these environment variables they skip:

```sh
swift build --product MathMLExternalRender
MATHML_NATIVE_RENDERER="$(swift build --show-bin-path)/MathMLExternalRender" \
  MATHML_BROWSER_NODE="$(command -v node)" \
  /tmp/mathml-validation-venv/bin/python -m unittest discover \
  -s tools/externalvalidation -p test_tools.py
```

The `external-debug` and `external-release` Queuekeeper lanes run the pinned subset, the font oracle and
the bundled corpora in debug and release and keep their JSON reports
([bounds](gate-measurements.md#bounds)). The normal `swift test` suite
includes them as well. No test runs in GitHub Actions. Broader corpus/browser/fuzz jobs remain on
demand, with no periodic scheduler.
