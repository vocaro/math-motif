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

### Combined application size and performance

The following measurements compare the final application defaults with a build explicitly selecting
every Rust alternative. They use the same source and pinned Rust toolchain as the component
comparisons, with the default Windows and Android libraries taken from the
[validated preview release packages](https://github.com/vocaro/mathml-motif/actions/runs/50527956874)
and the all-Rust variants from the
[encoding comparison workflow](https://github.com/vocaro/mathml-motif/actions/runs/50527956852).
Apple archives were built and measured locally. The
[combined measurement record](../tools/layoutperformance/baselines/combined-2026-12-19.json)
also includes paired Apple package timings using the [general baseline formulas](../tools/layoutperformance/data/formulas.tsv).

| Platform or artifact | Application default bytes | All-Rust bytes | Saved bytes |
| --- | ---: | ---: | ---: |
| macOS core archive | 3,481,632 | 4,082,280 | 600,648 (14.7%) |
| iOS simulator core archive | 3,483,488 | 4,084,904 | 601,416 (14.7%) |
| iOS device core archive | 3,488,168 | 4,089,608 | 601,440 (14.7%) |
| Windows x64 DLL | 2,641,920 | 3,117,056 | 475,136 (15.2%) |
| Windows ARM64 DLL | 2,323,456 | 2,755,584 | 432,128 (15.7%) |
| Android arm64-v8a library | 2,212,000 | 2,417,792 | 205,792 (8.5%) |
| Android armeabi-v7a library | 1,645,860 | 1,835,036 | 189,176 (10.3%) |
| Android x86_64 library | 2,472,504 | 2,687,688 | 215,184 (8.0%) |
| Android x86 library | 2,575,036 | 2,789,256 | 214,220 (7.7%) |
| Android four-ABI compressed AAR | 4,836,845 | 5,457,907 | 621,062 (11.4%) |

On Apple, the stripped macOS probe executable saves 411,488 bytes with the application defaults.
All combined Apple probe results matched. On the macOS main thread, median parse-plus-layout times
increased by 1.1–4.8 percent across six representative formulas. On the iOS simulator main thread
they increased by 2.6–16.6 percent. The individually paired component measurements below record
performance on Android and Windows as well as Apple, and account for the selection of each default.

#### Repeat on a quieter Apple host

The same combined comparison was repeated on December 19, 2026, on an M1 Max running macOS 27.2
(26B123) and Xcode 27.2 (27B52), using the same core source, Swift probe, and six formulas. Both
configurations were built before Queuekeeper's exclusive admission. Each measurement used eight
interleaved process executions per configuration and five rounds of 500 calls, following a
separate warmup run of both executables excluded from the comparison. The iOS simulator was an
iPhone 17 Pro running iOS 27.2 (24B8117), matching the earlier simulator runtime.

The macOS measurement's one-minute host load stayed between 2.7 and 3.3. In the first iOS repeat,
CPU activity fell below 20 percent before timing, but the one-minute load still reflected
simulator startup and declined from 32.1 to 5.3. A further exclusive iOS run waited for the
one-minute load to fall below 5 and for three consecutive five-second CPU samples to be at least
80 percent idle. The load then stayed between 4.1 and 5.0 throughout the measured processes.

The table compares the application's native defaults with the all-Rust alternatives on the main
thread of the M1 Max. Times in microseconds are the sums of separately measured parse and layout
medians. Positive changes indicate higher latency with native defaults.

| Formula | macOS native / Rust (µs) | macOS change | iOS simulator native / Rust (µs) | iOS change |
| --- | ---: | ---: | ---: | ---: |
| `x+1` | 68.8 / 67.0 | +2.6% | 97.8 / 93.5 | +4.6% |
| Quadratic formula | 153.2 / 149.3 | +2.6% | 196.7 / 189.0 | +4.1% |
| Matrix | 194.9 / 190.3 | +2.5% | 261.0 / 255.8 | +2.0% |
| Wrapped sum | 183.2 / 180.7 | +1.4% | 263.5 / 253.5 | +4.0% |
| Mixed direction | 148.6 / 147.1 | +1.0% | 192.7 / 184.5 | +4.4% |
| Unicode text | 131.2 / 129.0 | +1.7% | 175.4 / 167.9 | +4.4% |

The layout-only medians decreased by 0.5–1.8 percent on macOS and varied from a 1.4 percent decrease
to a 1.7 percent increase on the settled iOS simulator. The net latency increase comes primarily
from the parser. Four-worker layout throughput was comparable (17,346 versus 17,253 layouts/s
on macOS and 10,150 versus 10,113 layouts/s on iOS, native versus Rust). These measurements
support the native defaults given the binary-size savings. All recorded probe results matched
across configurations and runs. The [second-host measurement record](../tools/layoutperformance/baselines/apple-repeat-m1-max-2026-12-19.json)
includes both iOS repeats, the macOS comparison, the individual process medians, and the
host-load readings. The iOS timing represents a simulator.

#### Combined Android and Windows comparisons

The [combined backend comparison workflow](https://github.com/vocaro/mathml-motif/actions/runs/50536836231)
compared the same six formulas using the selected application defaults and all-Rust alternatives.
Both Windows architectures and both Android x86_64 API levels used the same runner for each pair.
An Android 15 ARM64 emulator was also measured on the M1 Max under Queuekeeper exclusive admission,
with both APKs prebuilt. Before its measured runs, six consecutive five-second CPU readings showed
72.6–73.9 percent idle, and the one-minute host load stayed between 4.0 and 4.5 throughout timing.
Each configuration ran eight interleaved process executions of five rounds of 200 calls per
operation, followed by 200 individually timed warmed calls.

Each row shows the short-formula sum of median parse and layout wall times and the range of relative
changes across all six formulas. Positive changes indicate higher latency with the application
defaults. Four-worker throughput is the median layouts per second across the process executions.

| Platform and binding | `x+1`, native / Rust (µs) | Parse + layout change | Four-worker layouts/s, native / Rust |
| --- | ---: | ---: | ---: |
| Android ARM64 Kotlin, API 35 | 95.2 / 95.4 | −0.5% to +1.7% | 3,468 / 3,394 |
| Android x86_64 Kotlin, API 31 | 153.0 / 150.5 | −0.7% to +1.6% | 5,469 / 5,405 |
| Android x86_64 Kotlin, API 35 | 119.8 / 119.1 | −0.7% to +8.9% | 5,524 / 5,438 |
| Windows x64 C++ | 202.6 / 208.6 | −2.9% to +2.8% | 5,230 / 5,356 |
| Windows x64 C# | 200.3 / 198.3 | −2.7% to +1.3% | 4,989 / 5,067 |
| Windows ARM64 C++ | 136.8 / 135.0 | +1.0% to +1.5% | 9,648 / 9,815 |
| Windows ARM64 C# | 154.7 / 152.1 | +0.1% to +2.9% | 9,328 / 9,229 |

The largest Android wall-time difference was the API 35 emulator's mixed-direction formula.
Its combined median thread CPU time was 1.3 percent lower with the native defaults, suggesting
that scheduling contributed to the observed wall-time difference. The same formula on the
exclusively admitted ARM64 emulator had a 0.5 percent lower combined wall-time median.
The Windows combined median changes stayed within three percent. Windows parsing alone was
slower on the shared formulas with native XML, but its absolute cost remained small relative to
layout. Windows thread CPU accounting had coarse granularity, so the warmed call wall-time
distributions are the comparison's main timing measure.

All package-probe results matched. Each Android configuration passed all 50 package tests on
each emulator, and both Windows configurations passed the native Rust, C++, and C# tests on
each architecture. These results support retaining the measured application defaults. The
[combined Windows and Android measurement record](../tools/layoutperformance/baselines/combined-windows-android-2026-12-19.json)
retains the binary sizes, host identities, per-formula summaries, individual process medians,
and the ARM64 host's load readings.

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

### XML parser measurements

Measured December 19, 2026, with the [XML workload](../tools/layoutperformance/data/xml.tsv), which
includes short markup, namespaces, flattened token content and a formula with a 4.5 KB comment.
Apple used 500 calls per round and Android and Windows used 200, in five rounds and three
interleaved process executions. The [machine-readable comparison](../tools/layoutperformance/baselines/xml-2026-12-19.json)
contains the complete results. The [hosted comparison](https://github.com/vocaro/mathml-motif/actions/runs/50525652286)
passed on both Windows architectures and Android API 31 and 35. All package-probe results matched.

Sizes are uncompressed library bytes and parse times are median individual wall times in
microseconds. The last column is the largest added parse time relative to the Rust parse-plus-layout
median for any formula, estimating the end-to-end cost attributable to changing the parser.

| Platform and binding | Native bytes | Rust bytes | Short parse, native / Rust (µs) | Comment parse, native / Rust (µs) | Maximum parse overhead |
| --- | ---: | ---: | ---: | ---: | ---: |
| macOS Swift | 3,805,744 | 3,871,536 | 2.04 / 0.92 | 6.46 / 5.83 | 4.2% |
| iOS simulator Swift | 3,807,592 | 3,873,168 | 4.92 / 1.21 | 12.62 / 6.79 | 6.8% |
| Android ARM64 Kotlin, API 35 | 2,202,376 | 2,254,712 | 3.21 / 1.88 | 35.00 / 5.71 | 54.2% |
| Android x86_64 Kotlin, API 31 | 2,460,320 | 2,518,856 | 14.93 / 5.49 | 66.30 / 9.85 | 51.7% |
| Android x86_64 Kotlin, API 35 | 2,460,320 | 2,518,856 | 12.11 / 4.86 | 80.15 / 13.81 | 45.6% |
| Windows x64 C++ | 2,902,016 | 2,952,192 | 5.00 / 3.80 | 9.30 / 11.80 | 0.8% |
| Windows x64 C# | 2,902,016 | 2,952,192 | 5.70 / 4.40 | 9.00 / 11.60 | 0.8% |
| Windows ARM64 C++ | 2,550,272 | 2,594,304 | 5.00 / 3.50 | 9.10 / 11.30 | 1.1% |
| Windows ARM64 C# | 2,550,272 | 2,594,304 | 6.80 / 4.50 | 9.20 / 11.50 | 1.7% |

The native XML implementations save 44–66 KB per library. Apple's native parser passed all 20
Rust parser contract tests and all 725 Swift release tests. The Windows native parser passed the
same Rust parser tests and its binding tests. The corrected Android parser also passed all 50 package
tests on each tested emulator. Its extra XML character and reference validation enforces malformed
input rejection without relying on permissive behavior of the SDK pull parser. The Apple reader
rejects DTD declarations before parsing, and XmlLite has DTD processing explicitly prohibited.

Apple and Windows have comparable end-to-end performance, so they use native XML parsing by default.
The iOS token-content formula's separately timed parse-plus-layout medians differed by 21.9 percent,
mostly during the layout operation whose inputs and implementation were identical. Its additional
parse time accounts for 4.3 percent of the Rust combined median. On Android, the SDK parser crossed
the performance threshold for the long-comment formula on all three runners. Android therefore
retains the Rust XML parser by default, with the native parser available through the build override.

## Build-time glyph ink selection

Apple and Windows application builds can measure every glyph's ink through the same native font object used to draw
it, which is the default on those platforms. Set `MATHML_MOTIF_INK=auto|native|rust` independently of the other backend selections. The native
option uses CoreText glyph rectangles or DirectWrite design glyph metrics. The native build omits Rust's outline measurement code; the font host must supply a
measurer when loading each face. Rust remains the standalone default and continues to measure
outlines, with native callbacks available for glyph types that the Rust outline reader does not
support. Android retains Rust outline measurement because its SDK glyph measurements did not meet
the existing layout precision tests.

### Glyph ink measurements

Measured December 19, 2026, using the [glyph ink workload](../tools/layoutperformance/data/ink.tsv)
with accents, stretchy glyphs, mixed glyph outlines, and a matrix. Each configuration ran three
interleaved processes, five rounds in each, and 500 calls per Apple round or 200 per Android and
Windows round. The [machine-readable comparison](../tools/layoutperformance/baselines/ink-2026-12-19.json)
includes all operations, resource measurements, and the Android geometry diagnostics. The
[hosted comparison](https://github.com/vocaro/mathml-motif/actions/runs/50525480877) passed for both
Windows architectures. The Android experiment deliberately retains the failed tests in its artifacts.

Sizes are uncompressed library bytes and times are individual layout medians in microseconds.
The final column counts differing probe results across all measured operations and threads.

| Platform and binding | Native bytes | Rust bytes | Accents, native / Rust (µs) | Stretchy fraction, native / Rust (µs) | Result differences |
| --- | ---: | ---: | ---: | ---: | ---: |
| macOS Swift | 3,541,360 | 3,870,448 | 63.62 / 63.71 | 86.50 / 87.29 | 0 |
| iOS simulator Swift | 3,542,864 | 3,872,056 | 104.23 / 108.67 | 143.73 / 136.75 | 0 |
| Android ARM64 Kotlin, API 35 | 2,046,224 | 2,254,128 | 79.12 / 78.08 | 106.58 / 108.75 | 8 |
| Android x86_64 Kotlin, API 31 | 2,282,432 | 2,517,984 | 151.18 / 152.82 | 197.53 / 199.85 | 8 |
| Android x86_64 Kotlin, API 35 | 2,282,432 | 2,517,984 | 161.09 / 162.61 | 218.04 / 221.40 | 8 |
| Windows x64 C++ | 2,691,584 | 2,951,680 | 280.50 / 287.65 | 376.60 / 381.15 | 0 |
| Windows x64 C# | 2,691,584 | 2,951,680 | 286.55 / 276.60 | 384.10 / 375.35 | 0 |
| Windows ARM64 C++ | 2,365,952 | 2,593,280 | 195.90 / 195.15 | 271.40 / 270.80 | 0 |
| Windows ARM64 C# | 2,365,952 | 2,593,280 | 205.30 / 207.25 | 278.40 / 283.55 | 0 |

Apple saves about 329 KB from its Rust archive and 199 KB from the stripped macOS executable.
Windows saves 227–260 KB from the DLL. The native and Rust configurations matched all probe results
on Apple and Windows, and their layout medians remained comparable. The macOS native configuration
passed all 725 Swift release tests and both Windows configurations passed the native and binding
tests. Native ink is the application default on those platforms.

Android's native candidate saved about 208–236 KB per measured ABI, with comparable timing, but
failed six of 49 geometry tests on all three runners. Even with linear and subpixel text enabled and
hinting disabled, the SDK bounds changed every formula's measured geometry in the workload. The
stretchy-fraction probe, for example, reported 23.590 units below the baseline with native bounds
and 21.080 with Rust bounds. Its results are retained as a diagnostic comparison, and the
experimental implementation can be reproduced from the
[candidate commit](https://github.com/vocaro/mathml-motif/commit/eecf8c6e9e955ce6b31829d91d6704a98366c251).
The supported Android application build uses Rust outline measurement, with its existing native
fallback for images and color glyphs.

## Other components

Native font discovery and fallback are already standard on the application platforms. Their Rust
alternative requires a way to give the native renderer the exact faces selected by the Rust font
resolver. The remaining font-data code reads OpenType MATH tables, character-to-glyph mappings,
variation coordinates, and design metrics for those same faces. Native ink measurement removes the
outline-measuring portion while retaining the other font-data services needed by layout and shaping.

The shaping engine needs per-glyph source clusters, explicit direction and script, surrounding text,
and the OpenType `ssty` feature under the `math` script. Android's SDK
[`PositionedGlyphs`](https://developer.android.com/reference/android/graphics/text/PositionedGlyphs)
provides glyph IDs, positions and selected fonts. The source cluster array is absent. Apple's
CoreText automatically determines the script, which the previous Swift implementation found
prevented `ssty` from applying to STIX Two Math's Latin characters. DirectWrite has richer shaping
interfaces, including script analysis and glyph cluster mapping. A candidate would need to
preserve the math-script feature selection and the cluster semantics used for alignment and wrapping.
The shared Rust shaper remains necessary for consistent output across these platforms. A compatible
replacement can be measured using the same package probes and shaping fixtures.

[Documentation index](../README.md#documentation)
