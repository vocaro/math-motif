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
build scripts as the encoding decoder. The two selections are independent. The standalone Rust
and C packages enable `rust-graphemes` by default; to build without its Unicode tables, select
`--no-default-features --features native-graphemes` on a supported platform.

The native options use CoreFoundation composed-character ranges on Apple and the public ICU
character break iterator on Android and Windows. Android's API is available from API 31, the
package's minimum. The Windows native option requires Windows 10 version 1903 or newer, which
provides the combined ICU library. The Rust option supports the package's full OS range and uses
the same pinned Unicode rules across platforms. Native boundary rules can differ according to the
OS Unicode version and character range API.

## Build-time bidirectional analysis selection

The core resolves embedding levels for each paragraph, resets trailing whitespace and controls on
wrapped lines, and orders runs before shaping. Android and Windows provide the public ICU bidi APIs.
Select the implementation with `MATHML_MOTIF_BIDI=auto|native|rust`. Android defaults to native
ICU, while Windows defaults to Rust to preserve support for Windows 10 releases before version 1903.
Apple's SDK exposes direction
through shaped CoreText runs but lacks a public API for resolving the complete embedding levels
independently of shaping, so Apple always uses the Rust implementation. Direct Cargo builds select
`rust-bidi` or `native-bidi` in the same manner as grapheme segmentation.

## Other components

Native font discovery and fallback are already standard on the application platforms. Their Rust
alternative requires a way to give the native renderer the exact faces selected by the Rust font
resolver. XML parsing, glyph metrics and text shaping
are candidates for further native backends, subject to the same functional and performance policy.

[Documentation index](../README.md#documentation)
