# Third-party notices

Math Motif is distributed under the [MIT License](https://github.com/vocaro/math-motif/blob/main/LICENSE). These notices cover the material incorporated into the engine and the separate resources used to test it.

## Redistributing MathMotif

**Compiled libraries and apps.** Include readable copies of the following files in your distribution, for example in bundled acknowledgments or accompanying documentation.

| Material | Files to include |
| --- | --- |
| Math Motif and attribution | [LICENSE](https://github.com/vocaro/math-motif/blob/main/LICENSE) and this file (`THIRD_PARTY_NOTICES.md`) |
| Compiled dependencies | [RUST-CRATES.txt](RUST-CRATES.txt) for the distributed build and any architecture-specific reports |
| Generated [MathML Core tables](#mathml-core) | [W3C-LICENSE.txt](W3C-LICENSE.txt) |
| [LaTeX symbols and parser regression cases](#latex-input-sources), when LaTeX is enabled | [SwiftMath-MIT.txt](SwiftMath-MIT.txt), [AndroidMath-MIT.txt](AndroidMath-MIT.txt), and [iosMath-MIT.txt](iosMath-MIT.txt) |
| [MathCAT](#mathcat) adaptations | [MathCAT-MIT.txt](MathCAT-MIT.txt) |
| [Speech Rule Engine](#speech-rule-engine) adaptations | [SRE-Apache-2.0.txt](SRE-Apache-2.0.txt) and [SRE-NOTICE.txt](SRE-NOTICE.txt) |

A link to the repository alone does not supply those copies. SwiftPM does not automatically copy them into your app. For the Apple package, take `LICENSE` and `doc/licenses/` from the matching release source. For the Android and Windows ZIPs and the NuGet package, keep the included `LICENSE` and `licenses/` directory with the binaries. NuGet includes separate Rust reports for Windows x64 and ARM64.

**Source distributions.** Retain `LICENSE`, this file, the other files in [doc/licenses](.), the licenses and notices for [test fixtures](#test-fixtures), and the adaptation notices in the affected Swift and Rust files. Keep those notices when modifying the adapted material and identify further changes.

These instructions preserve the upstream MIT notice condition and Apache-2.0 [section 4](https://www.apache.org/licenses/LICENSE-2.0) requirements.

## LaTeX input sources

The LaTeX parser's command-to-symbol table (`src/core/src/latex/symbols.rs`) adapts entries from the following MIT-licensed projects and maps their atom classes to presentation MathML tokens. The shared equivalence corpus (`tests/fixtures/formulas/input-formats.json`) also adapts a delimiter regression case from AndroidMath. The parser, layout, drawing, and speech engines run independently of these libraries.

- [AndroidMath](https://github.com/gregcockroft/AndroidMath/tree/170d8e373f3a345727ef1ada2ec34907de1fa1c8), Copyright (c) 2018 AndroidMath. The [atom factory](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/main/java/com/agog/mathdisplay/parse/MTMathAtomFactory.kt) and [builder tests](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/test/java/com/agog/mathdisplay/BuilderUnitTest.kt) are the sources. The complete license is in [AndroidMath-MIT.txt](AndroidMath-MIT.txt).
- [SwiftMath](https://github.com/mgriebling/SwiftMath/tree/c4e9bd8c572266dfde749673e0119548ff25face), Copyright (c) 2023 Computer Inspirations. Selected mappings and corrections come from its [atom factory](https://github.com/mgriebling/SwiftMath/blob/c4e9bd8c572266dfde749673e0119548ff25face/Sources/SwiftMath/MathRender/MTMathAtomFactory.swift). The complete license is in [SwiftMath-MIT.txt](SwiftMath-MIT.txt).
- [iosMath](https://github.com/kostub/iosMath), Copyright (c) 2013 MathChat. Both projects derive from iosMath and their source headers credit Kostub Deshmukh's Objective-C implementation. The original license is in [iosMath-MIT.txt](iosMath-MIT.txt).

The bundled fonts in the upstream projects have their own GUST Font License or SIL Open Font License terms, and AndroidMath also includes separately licensed FreeType material. The adaptations here use the MIT-licensed parsing materials.

## Speech sources

Selected vocabulary and regression expectations come from the two projects below. Their license conditions apply to those adaptations. Math Motif bundles neither speech engine and requires neither at runtime.

## MathCAT

[DAISY MathCAT](https://github.com/daisy/MathCAT), revision `85c89a37073d6efdb08efba5765dd69c7efddaf9`.

Copyright (c) 2022 NSoiffer

Licensed under MIT; the complete copyright and permission notice is retained in [MathCAT-MIT.txt](MathCAT-MIT.txt).

Adapted material: the symbol and accent names that the [wording audit](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md#further-symbols-and-accents) marks M, and the [wording of equation lines and binomials](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md#labels-binomials-and-strikes) and [of cases and an exclamation mark](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md#equations-cases-boxes-and-what-is-over-a-base) that it does, French and German accent names and ∂ names, German ∮ name, French comparison wording, Spanish double-dot accent name, English/French multiscript names, French and Spanish ordinal-root templates, English point name, the tensor multiscript regression structure, and selected regression expectations. References for retained wording are also recorded in the [speech wording audit](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md).

## Speech Rule Engine

[Speech Rule Engine](https://github.com/Speech-Rule-Engine/speech-rule-engine), revision `28cac44da8eba13bce646823183e959d6d943e79`.

Copyright 2014-2018 Volker Sorge

Licensed under Apache License, Version 2.0. The complete license is retained in [SRE-Apache-2.0.txt](SRE-Apache-2.0.txt), and the upstream NOTICE is retained unchanged in [SRE-NOTICE.txt](SRE-NOTICE.txt).

Adapted material: selected accent and operator names, with the symbol and accent names that the [wording audit](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md#further-symbols-and-accents) marks S, from the English, French, German, Spanish and Italian `mathmaps` files; the [wording of equation labels, binomials and strikes](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md#labels-binomials-and-strikes) and [of cases, scripts over and under a base and an exclamation mark](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md#equations-cases-boxes-and-what-is-over-a-base) marked S; underbar actions, brace names and Italian caron wording; bounded ordinal/digit vocabulary from number maps and number rules; punctuation and space names; German overbar wording; Italian ClearSpeak bar wording; French left- and right-script labels and German/Spanish/Italian positional script labels; and selected regression expectations, including root readings. Compound closing phrases are composed for Math Motif, and its reading order follows source order. In Math Motif these are incorporated into Rust phrase templates and isolated test formulas, with existing operand and alias handling. The affected vocabulary and test files prominently identify this adaptation. The [audit](https://github.com/vocaro/math-motif/blob/main/doc/speech-wording-audit.md) records exact source files and decisions. These adaptations retain the Apache license and notice obligations.

The adapted ClearSpeak fixtures also carry these attribution notices, retained here from the pinned source files:

- German [root fixtures](https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/de/clearspeak/clearspeak_roots.json): "This work was sponsored by ETH Zurich".
- Italian [root fixtures](https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/it/clearspeak/clearspeak_roots.json): "With support from TextHelp."
- German [adornments fixtures](https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/de/clearspeak/clearspeak_part3_adornments.json): "This work was sponsored by ETH Zurich".
- Italian [adornments fixtures](https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/it/clearspeak/clearspeak_part3_adornments.json): "With support from TextHelp."

SRE's full original NOTICE is included for preservation. Math Motif does not use SRE's browser or Node dependencies, including wicked good XPath.

## MathML Core

The core's operator dictionary and mathvariant tables are generated from the tables of [MathML Core](https://www.w3.org/TR/mathml-core/), Copyright © 2025 World Wide Web Consortium, under the [W3C Software and Document License](https://www.w3.org/copyright/software-license-2023/). The notice, the revision used and the changes are in [W3C-LICENSE.txt](W3C-LICENSE.txt).

## Rust crates

[The crate report](RUST-CRATES.txt) lists dependencies and license texts. `tools/rust/crate_licenses.py` generates it from Cargo metadata. The Android and Windows release builds generate reports for their selected targets and features.

## Typography

The layout follows MathML Core, the OpenType MATH specification and Appendix G of *The TeXbook*. Apple platforms supply STIX Two Math (Copyright 2001–2021 The STIX Fonts Project Authors, SIL Open Font License 1.1). Math Motif does not distribute the font. The fontTools test reference includes numeric data decoded from that installed font.

## Test fixtures

The library targets exclude the test resources. Keep the relevant licenses and attribution with any test data you redistribute.

### Standards tests and fonts

The external-validation tests contain WPT-derived assertions and purpose-built test fonts from web-platform-tests, pinned to revision `38d608e1005d6d7f0fecefb3b7b14109ab3c3b1d`. Copyright © web-platform-tests contributors; the test fonts also retain their embedded Copyright (c) 2016 MathML Association notices. They are distributed under the [WPT 3-Clause BSD license](https://github.com/vocaro/math-motif/blob/main/tests/fixtures/wpt/WPT-LICENSE.md). Only their packaging changes from WOFF to sfnt; original MATH metrics are preserved. The supplemental operator tests include the original Ahem.ttf unchanged. Ahem belongs to the public domain; its embedded name-table declaration provides CC0 for jurisdictions that do not recognize that status.

The [bidirectional test font and generator](https://github.com/vocaro/math-motif/blob/main/tools/biditext/generate_font.py) and the [variable MATH test font](https://github.com/vocaro/math-motif/blob/main/tools/mathvariation/generate_font.py) are dedicated to the public domain under CC0 1.0.

### Bundled test corpora

The [test corpora](https://github.com/vocaro/math-motif/tree/main/tests/fixtures/corpora) contain the following excerpts.

- MathML excerpts from OpenStax *Precalculus 2e*, Jay Abramson and contributing authors, Rice University, pinned to `openstax/osbooks-college-algebra-bundle` revision [`4922e46ebc04326979e19392ccc2384cb8b9076c`](https://github.com/openstax/osbooks-college-algebra-bundle/tree/4922e46ebc04326979e19392ccc2384cb8b9076c). That snapshot is licensed CC-BY-4.0. Access for free at https://openstax.org/details/books/precalculus-2e. The complete license, original README and collection license metadata are retained in `openstax-precalculus/`. The importer extracted MathML, normalized namespaces and whitespace, inferred display mode and selected a stratified sample of 100 equations. Current upstream editions use different terms; those editions are not the source of the bundled excerpts.
- SRE MathML input excerpts from four Mathspeak regression files at the Apache-2.0 revision listed above. The complete license and unchanged upstream NOTICE are retained in `sre-mathspeak/`, together with a separate adaptation notice. The importer added standalone MathML wrappers, removed exact duplicates and speech expectations, and recorded expected rejection for three incomplete script pairs.

Each manifest records source URLs, hashes and per-case provenance. See the [regeneration instructions](https://github.com/vocaro/math-motif/blob/main/doc/developer-guide.md#regenerating-the-bundled-corpora). The textbook attribution applies when distributing the corpus. The library packages exclude the corpus.

## Optional validation tools and data

The separately sampled Calculus inputs retain CC-BY-NC-SA-4.0 and attribution in local corpus outputs; those inputs and renderings are not distributed with this repository or library. Their source pins and measured results are retained here.

Optional tooling uses fontTools (MIT), lxml (BSD), Pillow (HPND), and Playwright (Apache-2.0) as separately installed development dependencies.
