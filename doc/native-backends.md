# Native backends

Application builds use public SDK or operating-system facilities when they provide the behavior
MathML Motif needs and achieve comparable performance. This reduces the code and data distributed
with an app and allows the platform to make use of its font and text services. The mathematical
layout engine, MathML semantics, operator dictionary, and mathematical speech remain shared.

Every proposed replacement must pass the relevant functional tests and be measured against the
Rust implementation on the target platform, with the same workload, fonts, toolchain and OS.
[Platform baselines](platform-baselines.md) record the first measurements. In a controlled
comparison, a reproducible regression of about 20 percent in representative end-to-end latency
or throughput is a starting point for retaining the faster implementation; the absolute cost,
size savings, memory and API availability also determine the default. Add component-specific
workloads when the shared formulas do not exercise the affected work.

The application build scripts accept independent `auto`, `native`, and `rust` selections for each
supported service. The application defaults are:

| Service | Apple | Android | Windows |
| --- | --- | --- | --- |
| Legacy XML encoding | Native | Native | Native |
| Grapheme segmentation | Rust | Rust | Rust |
| Bidirectional analysis | Rust | Native | Rust |
| XML parsing | Native | Rust | Native |
| Glyph ink measurement | Native | Rust | Native |

A build using the complete set of Rust alternatives can be requested with:

```sh
MATHML_MOTIF_ENCODINGS=rust MATHML_MOTIF_GRAPHEMES=rust MATHML_MOTIF_BIDI=rust \
    MATHML_MOTIF_XML=rust MATHML_MOTIF_INK=rust scripts/build-rust-core.sh
```

Use the same variables with `scripts/build-android.sh` or `scripts/build-windows.sh`. Standalone Cargo
builds use the Rust implementations by default, and Linux CI explicitly exercises them together.
The application bindings still use the platform's font discovery and graphics APIs to draw.

## Build-time encoding selection

Application builds have a configurable legacy XML encoding decoder. Select it with the environment
variable `MATHML_MOTIF_ENCODINGS` when building from a checkout:

| Selection | Behavior |
| --- | --- |
| `auto` (default) | Use the platform's selected default, currently the native decoder on each platform. |
| `native` | Use Foundation, Java Charset, or Windows code pages. |
| `rust` | Use the Rust core's `encoding_rs` tables for supported legacy encodings. |

```sh
MATHML_MOTIF_ENCODINGS=rust scripts/build-rust-core.sh
MATHML_MOTIF_ENCODINGS=rust scripts/build-android.sh
MATHML_MOTIF_ENCODINGS=rust scripts/build-windows.sh
```

On Apple, the local XCFramework's generated C header exposes a compile-time constant to the Swift
wrapper, matching the linked Rust build. Android records its selection in the generated JNI
directory: Gradle compiles the corresponding Kotlin source set and the build script rebuilds
previously built ABIs when switching selections. Windows can also select the Cargo feature
`rust-encodings` directly when building the `mathml-motif-windows` package. Switch back with
`MATHML_MOTIF_ENCODINGS=native` and repeat the build command. Published Apple archives use the
native default. Standalone Rust and C builds continue to use their Cargo feature defaults.

The legacy character set names and mappings are those of the selected decoder, so they can vary
between implementations and OS versions. The shared XML parser enforces the same MathML tree
contract, input limits and rejection of document type declarations in both configurations.

### Encoding measurements

Measured December 19, 2026, on the same hosts as the [general platform baseline](platform-baselines.md).
Each pair of configurations used the same [Latin-1 workload](../tools/layoutperformance/data/encoding.tsv)
and three interleaved process executions, each with five rounds and individual warmed timings.
Apple used 500 calls per round and Android and Windows used 200. The
[machine-readable comparison](../tools/layoutperformance/baselines/encoding-2026-12-19.json)
contains the full results. Windows and hosted Android reports are also available in the
[successful encoding comparison workflow](https://github.com/vocaro/mathml-motif/actions/runs/50517914913).

Sizes are uncompressed native-library bytes, using the static archive on Apple, the measured ABI's
library from the AAR on Android, and the native DLL on Windows. Parse times are median individual
wall time in microseconds. The final column estimates the relative cost of parsing plus layout for
the short formula by summing their separately measured medians (a positive number favors Rust).

| Platform and binding | Native bytes | Rust bytes | Short parse, native / Rust (µs) | Wrapped parse, native / Rust (µs) | Short parse + layout, native overhead |
| --- | ---: | ---: | ---: | ---: | ---: |
| macOS Swift | 3,876,536 | 4,082,480 | 2.62 / 1.12 | 3.96 / 2.04 | 3.5% |
| iOS simulator Swift | 3,878,096 | 4,085,048 | 3.67 / 1.46 | 5.21 / 2.29 | 11.9% |
| Android ARM64 Kotlin | 2,254,432 | 2,420,752 | 4.46 / 2.67 | 5.12 / 2.75 | 2.1% |
| Android x86_64 Kotlin | 2,518,704 | 2,688,128 | 8.94 / 5.14 | 9.75 / 5.38 | 0.9% |
| Windows ARM64 C++ | 2,593,280 | 2,755,584 | 17.50 / 3.30 | 18.30 / 3.80 | 11.3% |
| Windows ARM64 C# | 2,593,280 | 2,755,584 | 18.50 / 4.10 | 21.20 / 5.30 | 11.5% |
| Windows x64 C++ | 2,951,680 | 3,116,544 | 16.00 / 3.00 | 17.10 / 3.60 | 8.2% |
| Windows x64 C# | 2,951,680 | 3,116,544 | 16.30 / 3.00 | 18.70 / 5.30 | 12.4% |

The native decoder saves about 164 KB in the stripped macOS probe (2,820,592 versus 2,984,768 bytes)
and about 537 KB in the local four-ABI Android AAR (4,917,712 versus 5,455,084 bytes). The Windows
C++ and C# bindings share the same DLL, so its size saving is independent of the host language.

The initial comparison identified overhead in the Apple and Android adapters. Scanning the XML
declaration as ASCII bytes on Apple reduced the native short-formula parse median on macOS from
33.46 to 2.62 µs. Reusing the Android declaration pattern reduced its ARM64 native median from
8.50 to 4.46 µs. Windows consults the registry when resolving a legacy character set name, which is
a candidate for future profiling.

The results support retaining the native default on all current application platforms. The Rust
variants parsed the legacy workload more quickly, while the native configurations saved substantial
binary space and the estimated short-formula parse-plus-layout overhead was below the 20 percent
threshold on every platform. Apps that concentrate on parsing can select the Rust decoder.
Both configurations returned the same results for every encoding-workload operation and passed the
platform tests exercised by the comparison.

## Build-time grapheme segmentation selection

Extended grapheme clusters are used for stack columns, fences, spoken characters and locale
matching. Select their implementation with `MATHML_MOTIF_GRAPHEMES=auto|native|rust` in the same
build scripts as the encoding decoder. The two selections are independent. `auto` currently selects
Rust on every platform. The standalone Rust
and C packages enable `rust-graphemes` by default; to build without its Unicode tables, select
`--no-default-features --features native-graphemes,rust-bidi,rust-xml` on a supported platform.

The native options use CoreFoundation composed-character ranges on Apple and the public ICU
character break iterator on Android and Windows. Android's API is available from API 31, the
package's minimum. The Windows native option requires Windows 10 version 1903 or newer, which
provides the combined ICU library. The Rust option supports the package's full OS range and uses
the same pinned Unicode rules across platforms. Native boundary rules can differ according to the
OS Unicode version and character range API.

### Grapheme measurements

Measured December 19, 2026, using the [grapheme workload](../tools/layoutperformance/data/graphemes.tsv)
with three interleaved executions per configuration and five rounds per execution. Apple used 500
calls per round, Android and Windows 200. The
[machine-readable comparison](../tools/layoutperformance/baselines/graphemes-2026-12-19.json)
contains timings for the complete workload, size measurements, and boundary audits. The hosted
Android and Windows jobs passed in the
[comparison workflow](https://github.com/vocaro/mathml-motif/actions/runs/50521603214).

The native and Rust implementations produced the same results for each measured operation. Sizes
are uncompressed core library bytes and times are median individual wall times in microseconds for
the Arabic decimal-digit stack. The audit counts matching results out of 9,261 synthetic combinations
of Unicode character classes, using the pinned Rust implementation (Unicode 18.0) as the oracle.

| Platform and binding | Native bytes | Rust bytes | Layout, native / Rust (µs) | Reading, native / Rust (µs) | Native audit matches |
| --- | ---: | ---: | ---: | ---: | ---: |
| macOS Swift | 3,849,416 | 3,876,504 | 75.00 / 73.96 | 9.75 / 8.25 | 7,248 |
| iOS simulator Swift | 3,851,256 | 3,878,104 | 132.06 / 125.19 | 11.38 / 9.33 | — |
| Android ARM64 Kotlin, API 35 | 2,229,472 | 2,254,432 | 105.15 / 94.02 | 18.67 / 9.04 | 9,215 |
| Android x86_64 Kotlin, API 31 | 2,493,712 | 2,518,688 | 222.05 / 201.77 | 35.96 / 22.23 | 9,215 |
| Android x86_64 Kotlin, API 35 | 2,493,712 | 2,518,688 | 170.88 / 161.81 | 22.43 / 15.29 | 9,215 |
| Windows x64 C++ | 2,927,616 | 2,951,680 | 243.35 / 226.00 | 27.70 / 19.30 | 9,215 |
| Windows x64 C# | 2,927,616 | 2,951,680 | 247.85 / 225.05 | 29.50 / 20.30 | 9,215 |
| Windows ARM64 C++ | 2,569,728 | 2,593,280 | 247.50 / 228.75 | 30.90 / 21.00 | 9,215 |
| Windows ARM64 C# | 2,569,728 | 2,593,280 | 262.00 / 239.90 | 32.80 / 22.50 | 9,215 |

The native implementations save 23–27 KB per library, and the four-ABI Android AAR is about
39 KB smaller. Apple's separately measured stripped macOS executable saves about 16 KB.
The native Android and Windows reading paths are 43–107 percent slower for the Arabic stack.
The ICU adapter creates a break iterator per non-ASCII string, which is a likely source of overhead. CoreFoundation differs
substantially from the pinned boundary rules, while the ICU versions tested differ mostly on
Indic conjunct sequences. The Rust implementation matched every audit case. The Apple boundary
audit ran on macOS; the iOS comparison exercised segmentation through the Swift package.

The size savings are modest, the slower reading paths exceed the 20 percent performance threshold,
and the boundary differences can change stack columns or spoken characters. Rust remains the
default on all platforms. Developers who prefer the OS rules can explicitly choose `native`.
Both Android configurations passed the 49 package tests on each tested emulator, both Windows
configurations passed the Rust and binding tests in the comparison workflow, and the macOS native
configuration passed all 725 Swift release tests. The release gate exercises the macOS native audit
alongside the standalone Rust configuration, which also runs in Linux CI and continues to be
available for WebAssembly.

## Build-time bidirectional analysis selection

The core resolves embedding levels for each paragraph, resets trailing whitespace and controls on
wrapped lines, and orders runs before shaping. Android and Windows provide the public ICU bidi APIs.
Select the implementation with `MATHML_MOTIF_BIDI=auto|native|rust`. Android defaults to native
ICU, while Windows defaults to Rust to preserve support for Windows 10 releases before version 1903.
Apple's SDK exposes direction through shaped CoreText runs. The public API lacks an operation for resolving the complete embedding levels
independently of shaping, so Apple always uses the Rust implementation. Direct Cargo builds select
`rust-bidi` or `native-bidi` in the same manner as grapheme segmentation.

### Bidirectional analysis measurements

Measured December 19, 2026, using the [bidirectional workload](../tools/layoutperformance/data/bidi.tsv),
with 200 calls in five rounds and three interleaved process executions per configuration. The
[machine-readable comparison](../tools/layoutperformance/baselines/bidi-2026-12-19.json)
records the complete workload and Unicode audit. The
[hosted comparison](https://github.com/vocaro/mathml-motif/actions/runs/50525205874) passed on both
Windows architectures and Android API 31 and 35. Sizes are uncompressed native-library bytes,
and times are median individual layout wall times in microseconds.

| Platform and binding | Native bytes | Rust bytes | Arabic and Latin, native / Rust (µs) | Wrapped text, native / Rust (µs) |
| --- | ---: | ---: | ---: | ---: |
| Android ARM64 Kotlin, API 35 | 2,212,656 | 2,254,416 | 117.48 / 117.81 | 638.92 / 640.98 |
| Android x86_64 Kotlin, API 31 | 2,473,040 | 2,518,768 | 366.85 / 360.26 | 1,742.52 / 1,736.53 |
| Android x86_64 Kotlin, API 35 | 2,473,040 | 2,518,768 | 200.92 / 203.13 | 1,176.66 / 1,164.13 |
| Windows x64 C++ | 2,900,992 | 2,951,680 | 426.10 / 426.55 | 2,341.00 / 2,377.30 |
| Windows x64 C# | 2,900,992 | 2,951,680 | 425.35 / 434.45 | 2,368.40 / 2,401.10 |
| Windows ARM64 C++ | 2,543,616 | 2,593,280 | 321.30 / 324.25 | 1,894.60 / 1,868.95 |
| Windows ARM64 C# | 2,543,616 | 2,593,280 | 330.25 / 329.70 | 1,888.45 / 1,874.65 |

The native implementations save 42–51 KB per library. Their representative layout medians are
within about two percent of the Rust medians. ICU ordinarily splits text at Unicode paragraph
separators. The adapter analyzes these as segment separators to preserve the core's single-paragraph
context. With that adjustment, every one of 12,288 stress cases matched the Rust visible-character
order and direction on every tested runner. In 755 cases, the resolved levels or order still differed
when the invisible directional formatting controls were included in the comparison. Both
implementations produced the same package-probe results and passed the shared layout and shaping
tests, including wrapped directional controls, along with the Android and Windows binding tests.

Android's supported OS versions all expose the ICU APIs, so `auto` selects native bidi there. The
Windows native option requires the combined ICU library from Windows 10 version 1903. The Rust
default preserves support for earlier Windows 10 versions. Apple's CoreText exposes the direction
of a shaped run, but the public SDK does not expose the pre-shaping embedding-level array this core
needs to break lines independently of shaping.

## Build-time XML parser selection

The Rust parser and native streaming parsers share the same bounded byte decoding and MathML tree
contract. `MATHML_MOTIF_XML=auto|native|rust` selects the parser independently of the encoding and
Unicode backends. The native options use Apple's libxml2 reader, Android's SDK pull parser in Kotlin,
and Windows XmlLite. `auto` selects the native parser on Apple and Windows, and Rust on Android.
In the Android application build the native parser is hosted by the Kotlin
binding; standalone Rust and C builds use the Rust XML parser by default.

## Build-time glyph ink selection

Apple and Windows application builds can measure every glyph's ink through the same native font object used to draw
it, which is the default on those platforms. Set `MATHML_MOTIF_INK=auto|native|rust` independently of the other backend selections. The native
option uses CoreText glyph rectangles or DirectWrite design glyph metrics. The native build omits Rust's outline measurement code; the font host must supply a
measurer when loading each face. Rust remains the standalone default and continues to measure
outlines, with native callbacks available for glyph types that the Rust outline reader does not
support. Android retains Rust outline measurement because its SDK glyph measurements did not meet
the existing layout precision tests.

## Other components

Native font discovery and fallback are already standard on the application platforms. Their Rust
alternative requires a way to give the native renderer the exact faces selected by the Rust font
resolver. The remaining font-data code reads OpenType MATH tables, character-to-glyph mappings,
variation coordinates, and design metrics for those same faces. Native ink measurement removes the
outline-measuring portion while retaining the other font-data services needed by layout and shaping.

The shaping engine needs per-glyph source clusters, explicit direction and script, surrounding text,
and the OpenType `ssty` feature under the `math` script. Android's SDK
[`PositionedGlyphs`](https://developer.android.com/reference/android/graphics/text/PositionedGlyphs)
provides glyph IDs, positions and selected fonts, but no per-glyph source cluster array. Apple's
CoreText automatically determines the script, which the previous Swift implementation found
prevented `ssty` from applying to STIX Two Math's Latin characters. DirectWrite has richer shaping
interfaces, including script analysis and glyph cluster mapping, but a candidate would need to
preserve the math-script feature selection and the cluster semantics used for alignment and wrapping.
The shared Rust shaper remains necessary for consistent output across these platforms. A compatible
replacement can be measured using the same package probes and shaping fixtures.

[Documentation index](../README.md#documentation)
