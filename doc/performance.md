# Performance and benchmarks

In paired builds, the [application defaults](developer-guide.md#native-backends) reduced the size of the Apple core archives by 14.7%, the Windows DLLs by 15.2–15.7% and the four-ABI Android AAR by 11.4% compared with selecting every Rust alternative. See [combined results](#combined-application-size-and-performance) for the corresponding latency and throughput measurements.

Use the [platform baselines](#platform-baselines) to compare a build against a fixed reference. For a backend decision, compare paired builds on the same host with the same fonts and workload. The [measurement tools](../tools/layoutperformance) run from the repository root.

The tables here are what the repository keeps of a measurement. The raw records that they summarize are links to a commit that has them. Do not add a raw record to the tree: every app that depends on the Swift package clones it.

- [Pipeline profile](#pipeline-profile) · [Rank the hotspots](#rank-the-hotspots)
- [Comparison with peers](#comparison-with-peers) · [Measure the peers](#measure-the-peers)
- [Combined builds](#combined-application-size-and-performance) · [Encoding](#encoding-measurements) · [Graphemes](#grapheme-measurements) · [Bidirectional text](#bidirectional-analysis-measurements) · [XML](#xml-parser-measurements) · [Glyph ink](#glyph-ink-measurements)
- [Concurrent layout](#concurrent-layout-performance) · [Reproduce the measurements](#concurrent-layout-measurements) · [Apple package probe](#layouts-through-the-package) · [Android and Windows probes](#android-and-windows-package-baselines)

## Platform baselines

The reference configuration uses the library and backend settings at `fe4d6e1` and package probes at `81a463d`. The [combined comparison](#combined-application-size-and-performance) uses the application defaults. All probes use the same [six-formula workload](../tools/layoutperformance/data/formulas.tsv) at 20 units, with STIX Two Math. The Android and Windows test font is pinned by `scripts/fetch-test-fonts.sh`. The platform chooses fallback fonts where STIX Two Math does not have a glyph.

Each probe ran three times, with five rounds of 200 calls for each operation, plus 200 individual warmed observations per process. The [package probe section](#layouts-through-the-package) describes the procedure and limitations. Apple runs used Queuekeeper exclusive admission. Android and Windows hosted results are available in the [platform baseline workflow artifacts](https://github.com/vocaro/math-motif/actions/runs/50514908392). The [machine-readable baseline](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/2026-12-19.json) retains the per-formula summaries, resource measurements, host and build identities, and artifact sizes and hashes.

### Binary size

All sizes in this table are bytes. The Apple package links a static archive into its application's executable. The Android AAR is a compressed distribution containing four native libraries. The Windows DLL is shared by the C++ and C# bindings. Use the corresponding size from the same platform and build configuration when evaluating a replacement backend.

| Artifact | Bytes |
| --- | ---: |
| macOS ARM64 static core | 3,876,536 |
| iOS/iPadOS ARM64 device static core | 3,882,632 |
| iOS ARM64 simulator static core | 3,878,096 |
| macOS stripped Swift probe executable | 2,821,120 |
| iOS simulator stripped Swift probe executable | 2,742,672 |
| Android AAR, local Mac build | 4,916,968 |
| Android AAR, hosted Linux build | 4,918,399 |
| Android ARM64 native library, local build | 2,254,432 |
| Android ARMv7 native library, local build | 1,682,488 |
| Android x86 native library, local build | 2,624,164 |
| Android x86_64 native library, local build | 2,519,688 |
| Android ARM64 native library, hosted build | 2,253,768 |
| Android ARMv7 native library, hosted build | 1,681,708 |
| Android x86 native library, hosted build | 2,623,368 |
| Android x86_64 native library, hosted build | 2,518,704 |
| Windows ARM64 native DLL | 2,593,280 |
| Windows x64 native DLL | 2,951,680 |
| Windows C# managed library, either architecture | 46,592 |
| Windows ARM64 C++ probe executable | 175,104 |
| Windows x64 C++ probe executable | 165,888 |

The Apple static archive includes code the final application linker may discard. Android's build already strips the native libraries; its AAR includes the production library and JNI classes, and the test fonts belong to instrumentation assets. Windows uses the release DLL produced by the dedicated library package build.

### Warm layout and bitmap rendering latency

Numbers are median / 95th-percentile individual wall time in microseconds (µs) from the main thread or Android instrumentation thread. The probes retain the batch CPU and wall times as well. These are platform-specific baselines; each future backend comparison should use the same machine, OS, fonts, workloads and release settings, with the builds interleaved under exclusive admission where available.

| Platform and binding | `x+1` layout | Quadratic layout | Mixed-direction layout | Quadratic bitmap rendering |
| --- | ---: | ---: | ---: | ---: |
| macOS 27.2.1, M5 Max, Swift | 41.8 / 44.4 | 89.5 / 95.3 | 90.0 / 96.8 | 10.2 / 10.7 |
| iOS 27.2 simulator, M5 Max, Swift | 80.5 / 180.1 | 147.2 / 343.1 | 142.2 / 266.3 | 11.5 / 19.2 |
| Android 15 ARM64 emulator, M5 Max, Kotlin | 52.1 / 99.2 | 116.5 / 141.2 | 104.9 / 127.0 | 13.0 / 16.3 |
| Android 15 x86_64 emulator, hosted, Kotlin | 107.4 / 197.8 | 311.8 / 1,183.4 | 284.1 / 717.1 | 31.1 / 57.6 |
| Windows 11 ARM64, hosted, C++ | 130.5 / 145.7 | 289.5 / 330.9 | 292.9 / 318.9 | 5,750.1 / 6,162.4 |
| Windows 11 ARM64, hosted, C# | 146.7 / 177.6 | 300.0 / 327.8 | 302.6 / 335.7 | 4,443.5 / 4,688.9 |
| Windows Server 2025 x64, hosted, C++ | 195.0 / 265.2 | 400.2 / 508.5 | 389.3 / 651.0 | 5,343.5 / 7,786.5 |
| Windows Server 2025 x64, hosted, C# | 198.2 / 340.9 | 405.8 / 470.4 | 406.3 / 502.7 | 4,054.4 / 4,394.8 |

The Windows bitmap path creates a WIC bitmap and Direct2D render target per call, initializes COM as needed, and copies the resulting pixels. Its timing includes those operations. The public API can also draw into a host's existing render target, an operation to measure separately when investigating this cost. The high hosted and simulator percentiles warrant interleaved repetitions before choosing a default based on performance.

### First layout, memory and concurrent throughput

The following are medians of three runs. First-layout time is for the first layout in the process (Apple's 512 KB worker thread, which runs before its main thread), after acquiring the style and parsing the first formula. Resident and peak memory are whole-process measurements including the host runtime. Layout throughput uses the whole workload with 1,200 layouts total, checking widths on one or four workers. Thread scheduling and runtime collection overhead are included.

| Platform and binding | First layout (ms) | RSS before / after / peak (MiB) | Layouts/s, 1 worker | Layouts/s, 4 workers |
| --- | ---: | ---: | ---: | ---: |
| macOS Swift | 5.415 | 5.8 / 20.6 / 20.6 | 10,957 | 20,600 |
| iOS simulator Swift | 10.541 | 26.5 / 50.8 / 50.8 | 4,469 | 9,620 |
| Android ARM64 emulator Kotlin | 0.559 | 104.1 / 125.2 / 531.8 | 8,902 | 5,077 |
| Android x86_64 emulator Kotlin | 1.117 | 102.9 / 123.7 / 472.9 | 3,375 | 6,109 |
| Windows ARM64 C++ | 2.664 | 8.7 / 34.6 / 35.2 | 3,199 | 10,218 |
| Windows ARM64 C# | 12.474 | 25.3 / 59.4 / 60.0 | 3,058 | 9,981 |
| Windows x64 C++ | 3.492 | 6.9 / 21.6 / 22.7 | 2,289 | 3,898 |
| Windows x64 C# | 15.154 | 23.6 / 57.7 / 60.5 | 2,227 | 5,310 |

Four workers delivered lower throughput than one worker on the ARM64 Android emulator and higher throughput on x86_64. These measurements include native callbacks, allocation and scheduling, so they cannot isolate the cause. Peak memory includes the instrumentation runtime and bitmap allocations.

### Correctness across the measured configurations

The spoken readings of all six formulas match exactly across the four language bindings. The layout width, ascent and descent of five of the six agree to the probe's three decimal places on all platforms. The mixed-direction formula uses platform-dependent system fallback fonts; its widths are 195.370 (Apple), 203.927 (Android), and 209.005 (Windows), with identical heights. Every probe verified that results were identical across repeats on its own platform, including the concurrent layout measurements.

## Pipeline profile

Measured December 24, 2026, on a Mac17,6 (Apple M5 Max, 18 cores, 36 GB) with macOS 27.3.1, Xcode 27.3 and Rust 1.95.0, under exclusive admission. The [pipeline workload](../tools/layoutperformance/data/pipeline.tsv) adds roots, limits and a continued fraction to the six shared formulas. The [machine-readable record](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/pipeline-2026-12-24.json) has every row, the resource measurements, the build identities and the profiles. [Rank the hotspots](#rank-the-hotspots) gives the commands. These measurements are of the macOS package alone: iOS, Android and Windows are not profiled.

### Where the time goes

Shares of the samples of a loop that takes each formula from its MathML to a bitmap and an accessibility description, with the fonts already loaded. Shares are of one build's own total, so what remains has a larger share in the current build. The rows are the largest identifiable parts and do not add up to 100%.

| Work | `df2a4d3` | Current | How it is treated |
| --- | ---: | ---: | --- |
| Reading the font's MATH table, with its constants and kerning | about 24% | under 0.1% | A face keeps its table for all layouts, and the table its constants. A layout with a device scale reads its own. |
| Shaping: bidirectional analysis, font fallback, HarfRust | 13.2% | 20.7% | A face keeps its choice of character map. The rest is left alone: HarfRust has 5.7% of the current total, and the remainder is spread over preparing and splitting the text. |
| Line breaking | 10.6% | 12.6% | Left alone: spread over building, measuring and assembling rows. |
| Drawing glyphs, in CoreText | 5.1% | 7.2% | Left alone: the system's own work. |
| MathML parsing in the core | 4.7% | 7.0% | Left alone: most of it is libxml2, which the [XML parser measurements](#xml-parser-measurements) compare with the alternative. |
| Turning the core's commands into Swift boxes | 5.1% | 6.7% | Left alone: it is the package's own representation. |
| Accessibility descriptions | 4.0% | 6.6% | Left alone. |
| Copying, placing and dropping boxes, also counted in the rows for layout | 9.0% | 5.8% | Copies of a box share what it draws. |
| Converting the style's color to sRGB | 1.3% | 1.9% | Left alone: a cache would gain at most this share. |
| CoreText fonts at each size | 1.0% | under 0.1% | Kept for the layouts that share a font. |
| Reading a radical sign's outline | 0.4% | under 0.1% | A face keeps the outlines it has read. |

The memory allocator accounts for 29–30% of both builds, across these rows rather than beside them. With a font the process has not used, which reads that font's file and tables, the current build spends 30% of the first layout on the MATH table, 17% on opening the file and making its face, and 14% on HarfRust's lookup tables. All three happen once for a font.

LaTeX parsing takes 0.5–2.5 µs for each formula of the [LaTeX workload](../tools/layoutperformance/data/latex-comparison.tsv), 3–9% of the time to parse and lay it out (medians of 15 rounds of 300 calls in one process).

### Layout latency by formula

Medians in microseconds of CPU time per layout on the main thread, with the least and greatest median of four processes. Each process ran five rounds of 200 calls.

| Formula | `df2a4d3` | Current | Change |
| --- | ---: | ---: | ---: |
| x+1 | 43.9 (43.0–44.4) | 13.3 (13.0–13.5) | -70% |
| quadratic formula | 97.0 (95.3–97.9) | 55.3 (54.6–55.9) | -43% |
| matrix | 121.3 (120.3–123.0) | 80.9 (79.3–82.4) | -33% |
| wrapped sum | 117.9 (116.6–119.0) | 75.1 (73.9–76.2) | -36% |
| mixed direction | 95.5 (94.2–99.8) | 52.4 (52.0–52.8) | -45% |
| unicode text | 81.9 (81.0–83.0) | 43.2 (42.2–43.5) | -47% |
| cube root | 60.9 (60.1–61.7) | 25.5 (24.9–26.3) | -58% |
| nested radicals | 92.4 (90.5–94.3) | 50.8 (50.4–51.4) | -45% |
| sum and integral | 116.1 (113.7–117.1) | 72.9 (71.7–73.9) | -37% |
| continued fraction | 93.3 (92.5–95.5) | 54.6 (53.8–54.8) | -41% |

The summed medians of the ten formulas are 920 and 524 µs, 43% less. Parsing, descriptions and rendering differ by under 1% in sum, which is within their spread. No layout size or description differs between the builds.

Each row below adds one change to the builds above it, and compares layout with the build before it over ten formulas on two threads:

| Kept or shared | Median change | Range | Rows slower |
| --- | ---: | ---: | ---: |
| MATH constants, where no size changes them | −2.3% | −4.8 to −0.4% | 0 of 20 |
| A face's MATH table | −30.6% | −63.4 to −23.0% | 0 of 20 |
| Outlines of radical signs | −0.5% | −6.6 to +0.9% | 7 of 20 |
| Sized CoreText fonts | −4.5% | −8.4 to −2.1% | 0 of 20 |
| What a box draws | −7.3% | −14.7 to −4.2% | 0 of 20 |
| A face's character map | −1.9% | −6.1 to +0.1% | 1 of 20 |

The outline cache matters only to formulas with radicals: nested radicals take 5–7% less, and formulas without one do not change.

### First use, memory, throughput and size

| Measurement | `df2a4d3` | Current |
| --- | ---: | ---: |
| First layout of the process, four processes (ms) | 5.3–9.8 | 5.1–6.5 |
| Peak resident memory after the workload (MiB) | 16.4–17.1 | 16.0–16.7 |
| Layouts per second, one worker | 10,354–10,506 | 17,770–18,194 |
| Layouts per second, four workers | 18,699–19,614 | 24,578–26,433 |
| Stripped probe executable (bytes) | 2,653,376 | 2,670,128 |
| macOS static core (bytes) | 3,595,432 | 3,609,528 |

The first layout varies too much between processes to show a difference.

## Comparison with peers

`peer_chart.py` times Math Motif, SwiftMath, KaTeX, MathJax, Safari, Firefox and Chrome on one Mac and draws a chart from the record. A [separate harness](../tools/layoutperformance/swiftmath/README.md) compares Math Motif with SwiftMath stage by stage, including the first render and drawing, with [recorded results](../tools/layoutperformance/swiftmath/measurements-macos.md).

### Markup to a finished layout

What is timed is the same for every renderer: it gets the text of a formula and must have a finished layout, with the formula's width known. Nothing is drawn.

| Renderer | Input | Timed work |
| --- | --- | --- |
| Math Motif | LaTeX, and MathML in a row of its own | `MathMLNode.parse` and `MathLayout` |
| SwiftMath | LaTeX | Setting `MTMathUILabel.latex` and laying out the label |
| Safari, Firefox, Chrome | MathML | Setting `innerHTML` and reading the element's width, which makes the browser lay it out |
| KaTeX | LaTeX | `katex.render` into the page without its hidden MathML, and reading the width |
| MathJax | LaTeX | `tex2svg` or `tex2chtml`, putting the result in the page, and reading the width |

- **Formulas.** The [workload](../tools/layoutperformance/data/peers.tsv) has six formulas that all the renderers support and draw alike, though not with the same spacing. A formula that a renderer draws at another size, such as SwiftMath's nested fractions, is left out.
- **Fonts.** All are at 20 units. Math Motif, SwiftMath and the browsers' MathML have the same Latin Modern Math file, SwiftMath's default. KaTeX has its own fonts and MathJax its STIX Two.
- **Warm calls.** Fonts are loaded and each formula is laid out 300 times before it is timed, so nothing here shows the first use. Each call repeats the same formula, so what a renderer keeps between calls counts for it: a browser can keep shaped words, and Math Motif keeps font tables.
- **Samples.** One sample is the mean of a batch of calls of at least 5 ms, because a browser's clock is too coarse for single calls. A batch includes the memory management that the calls cause. Each renderer has 30 batches in each of four processes, and every second pass over the renderers is reversed.
- **Browsers.** Firefox and Chrome are the installed applications, without a window. Safari is the system's WebKit in a small program of its own. The libraries run in all three, and the chart has each in the browser, and MathJax in the output, where it is fastest.
- **What differs.** A web page's layout goes through a document and its style rules, which a native app does not have, and the libraries run as JavaScript. The figures compare what an app or a page waits for, not the quality of the layout algorithms.
- **What is left out.** First use and drawing are not compared with the web renderers: a browser's start includes far more than math, and it paints in other processes that a page cannot time. Memory is left out for the same reason. AndroidMath has [measurements on a phone](../tools/layoutperformance/androidmath/measurements-redmi13.md) of its own.

### Measure the peers

Fetch the peers and build the native program, then measure under exclusive admission and draw the chart from the record:

```sh
scripts/build-rust-core.sh macos
python3 tools/externalvalidation/peers.py
qk admit --here -- python3 tools/layoutperformance/peer_chart.py build
qk admit --exclusive --here -- python3 tools/layoutperformance/peer_chart.py measure \
  --output .build/layoutperformance/measurements/peers.json
python3 tools/layoutperformance/peer_chart.py draw .build/layoutperformance/measurements/peers.json
python3 tools/layoutperformance/peer_chart.py table .build/layoutperformance/measurements/peers.json
```

This needs macOS, Firefox and Chrome, and Python with Pillow. `draw` writes `doc/renderings/peer-layout-times.svg` unless `--output` names another file. The chart's axis starts at zero, and a peer that is faster than Math Motif stands above it. The record has the hardware, the operating system, the version of each renderer, the workload, the load averages, and the median, 5th and 95th percentiles, extremes and process medians for each formula.

## Backend comparisons

### Combined application size and performance

The [size measurements](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/combined-2026-12-19.json) compare the default build with a build selecting all Rust alternatives. Both builds use the same source and pinned toolchain. The Windows and Android binaries come from the [release workflow](https://github.com/vocaro/math-motif/actions/runs/50527956874) and [comparison workflow](https://github.com/vocaro/math-motif/actions/runs/50527956852).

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

The stripped macOS probe executable saves 411,488 bytes. The release profile uses link-time optimization to discard unused code before the Apple build script combines the core into one object file.

#### Apple latency and throughput

On an M1 Max, the default configuration adds 1.0–2.6% to parse-plus-layout latency on macOS and 2.0–4.6% in the iOS simulator. Most of the difference comes from parsing. Each time below is the sum of the separate main-thread medians for parsing and layout.

| Formula | macOS native / Rust (µs) | macOS change | iOS simulator native / Rust (µs) | iOS change |
| --- | ---: | ---: | ---: | ---: |
| `x+1` | 68.8 / 67.0 | +2.6% | 97.8 / 93.5 | +4.6% |
| Quadratic formula | 153.2 / 149.3 | +2.6% | 196.7 / 189.0 | +4.1% |
| Matrix | 194.9 / 190.3 | +2.5% | 261.0 / 255.8 | +2.0% |
| Wrapped sum | 183.2 / 180.7 | +1.4% | 263.5 / 253.5 | +4.0% |
| Mixed direction | 148.6 / 147.1 | +1.0% | 192.7 / 184.5 | +4.4% |
| Unicode text | 131.2 / 129.0 | +1.7% | 175.4 / 167.9 | +4.4% |

Layout alone was 0.5–1.8% faster with the defaults on macOS. Simulator layout ranged from 1.4% faster to 1.7% slower. Four workers completed 17,346 versus 17,253 layouts/s on macOS and 10,150 versus 10,113 in the simulator, with defaults listed first. Both configurations produced identical probe results.

The [Apple measurements](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/apple-repeat-m1-max-2026-12-19.json) use macOS 27.2, Xcode 27.2 and an iPhone 17 Pro simulator running iOS 27.2. After warmup, each configuration ran eight interleaved processes with five rounds of 500 calls under exclusive admission. The table uses samples with one-minute host load below five at the start of timing. Simulator timings reflect the Mac’s hardware.

#### Android and Windows latency and throughput

The [hosted comparison](https://github.com/vocaro/math-motif/actions/runs/50536836231) uses the same runner for each pair of Windows or Android x86_64 builds. The Android 15 ARM64 emulator runs on an M1 Max under exclusive admission. Each configuration uses eight interleaved process executions with five rounds of 200 calls per operation, followed by 200 individually timed warmed calls.

Each row shows the short-formula sum of median parse and layout wall times and the range of relative changes across all six formulas. Positive changes indicate higher latency with the application defaults. Four-worker throughput is the median layouts per second across the process executions.

| Platform and binding | `x+1`, native / Rust (µs) | Parse + layout change | Four-worker layouts/s, native / Rust |
| --- | ---: | ---: | ---: |
| Android ARM64 Kotlin, API 35 | 95.2 / 95.4 | −0.5% to +1.7% | 3,468 / 3,394 |
| Android x86_64 Kotlin, API 31 | 153.0 / 150.5 | −0.7% to +1.6% | 5,469 / 5,405 |
| Android x86_64 Kotlin, API 35 | 119.8 / 119.1 | −0.7% to +8.9% | 5,524 / 5,438 |
| Windows x64 C++ | 202.6 / 208.6 | −2.9% to +2.8% | 5,230 / 5,356 |
| Windows x64 C# | 200.3 / 198.3 | −2.7% to +1.3% | 4,989 / 5,067 |
| Windows ARM64 C++ | 136.8 / 135.0 | +1.0% to +1.5% | 9,648 / 9,815 |
| Windows ARM64 C# | 154.7 / 152.1 | +0.1% to +2.9% | 9,328 / 9,229 |

The largest Android wall-time difference was the API 35 emulator's mixed-direction formula. Its combined median thread CPU time was 1.3 percent lower with the native defaults, suggesting that scheduling contributed to the observed wall-time difference. The same formula on the exclusively admitted ARM64 emulator had a 0.5 percent lower combined wall-time median. The Windows combined median changes stayed within three percent. Windows parsing alone was slower on the shared formulas with native XML, but its absolute cost remained small relative to layout. Windows thread CPU accounting had coarse granularity, so the warmed call wall-time distributions are the comparison's main timing measure.

Both configurations produced identical probe results. The [combined Windows and Android measurement record](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/combined-windows-android-2026-12-19.json) retains the binary sizes, host identities, per-formula summaries, individual process medians, and the ARM64 host's load readings.

### Encoding measurements

Measured December 19, 2026, on the same hosts as the [general platform baseline](#platform-baselines). Each pair of configurations used the same [Latin-1 workload](../tools/layoutperformance/data/encoding.tsv) and three interleaved process executions, each with five rounds and individual warmed timings. Apple used 500 calls per round and Android and Windows used 200. The [machine-readable comparison](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/encoding-2026-12-19.json) contains the full results. Windows and hosted Android reports are also available in the [encoding comparison workflow](https://github.com/vocaro/math-motif/actions/runs/50517914913).

Sizes are uncompressed native-library bytes, using the static archive on Apple, the measured ABI's library from the AAR on Android, and the native DLL on Windows. Parse times are median individual wall time in microseconds. The final column estimates the relative cost of parsing plus layout for the short formula by summing their separately measured medians (a positive number favors Rust).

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

The native decoder saves about 164 KB in the stripped macOS probe (2,820,592 versus 2,984,768 bytes) and about 537 KB in the local four-ABI Android AAR (4,917,712 versus 5,455,084 bytes). The Windows C++ and C# bindings share the same DLL, so its size saving is independent of the host language.

Apple scans the XML declaration as ASCII bytes. Android reuses a compiled pattern to read the declaration. Windows looks up legacy character set names in the registry.

Both decoders produced identical results. The Rust decoder parsed the legacy workload faster. The native decoder saves space and adds less than 20% to estimated parse-plus-layout time on each platform, so it is the default. For parsing-heavy apps, consider the [Rust decoder](developer-guide.md#build-time-encoding-selection).

### Grapheme measurements

Measured December 19, 2026, using the [grapheme workload](../tools/layoutperformance/data/graphemes.tsv) with three interleaved executions per configuration and five rounds per execution. Apple used 500 calls per round, Android and Windows 200. The [machine-readable comparison](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/graphemes-2026-12-19.json) contains timings for the complete workload, size measurements, and boundary audits. The hosted Android and Windows results are in the [comparison workflow](https://github.com/vocaro/math-motif/actions/runs/50521603214).

The native and Rust implementations produced the same results for each measured operation. Sizes are uncompressed core library bytes and times are median individual wall times in microseconds for the Arabic decimal-digit stack. The audit counts matching results out of 9,261 synthetic combinations of Unicode character classes, using the pinned Rust implementation (Unicode 18.0) as the oracle.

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

The native implementations save 23–27 KB per library, and the four-ABI Android AAR is about 39 KB smaller. Apple's separately measured stripped macOS executable saves about 16 KB. The native Android and Windows reading paths are 43–107 percent slower for the Arabic stack. The ICU adapter creates a break iterator per non-ASCII string, which is a likely source of overhead. CoreFoundation differs substantially from the pinned boundary rules, while the ICU versions tested differ mostly on Indic conjunct sequences. The Rust implementation matched every audit case. The Apple boundary audit ran on macOS; the iOS comparison exercised segmentation through the Swift package.

The size savings are modest, the slower reading paths exceed the 20 percent performance threshold, and the boundary differences can change stack columns or spoken characters. Rust remains the default on all platforms. Developers who prefer the OS rules can explicitly choose `native`.
### Bidirectional analysis measurements

Measured December 19, 2026, using the [bidirectional workload](../tools/layoutperformance/data/bidi.tsv), with 200 calls in five rounds and three interleaved process executions per configuration. The [machine-readable comparison](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/bidi-2026-12-19.json) records the complete workload and Unicode audit. The [hosted comparison](https://github.com/vocaro/math-motif/actions/runs/50525205874) covers both Windows architectures and Android API 31 and 35. Sizes are uncompressed native-library bytes, and times are median individual layout wall times in microseconds.

| Platform and binding | Native bytes | Rust bytes | Arabic and Latin, native / Rust (µs) | Wrapped text, native / Rust (µs) |
| --- | ---: | ---: | ---: | ---: |
| Android ARM64 Kotlin, API 35 | 2,212,656 | 2,254,416 | 117.48 / 117.81 | 638.92 / 640.98 |
| Android x86_64 Kotlin, API 31 | 2,473,040 | 2,518,768 | 366.85 / 360.26 | 1,742.52 / 1,736.53 |
| Android x86_64 Kotlin, API 35 | 2,473,040 | 2,518,768 | 200.92 / 203.13 | 1,176.66 / 1,164.13 |
| Windows x64 C++ | 2,900,992 | 2,951,680 | 426.10 / 426.55 | 2,341.00 / 2,377.30 |
| Windows x64 C# | 2,900,992 | 2,951,680 | 425.35 / 434.45 | 2,368.40 / 2,401.10 |
| Windows ARM64 C++ | 2,543,616 | 2,593,280 | 321.30 / 324.25 | 1,894.60 / 1,868.95 |
| Windows ARM64 C# | 2,543,616 | 2,593,280 | 330.25 / 329.70 | 1,888.45 / 1,874.65 |

The native implementations save 42–51 KB per library. Their representative layout medians are within about two percent of the Rust medians. ICU ordinarily splits text at Unicode paragraph separators. The adapter analyzes these as segment separators to preserve the core's single-paragraph context. With that adjustment, every one of 12,288 stress cases matched the Rust visible-character order and direction on every tested runner. In 755 cases, the resolved levels or order still differed when the invisible directional formatting controls were included in the comparison. Both implementations produced the same package-probe results and passed the shared layout and shaping tests, including wrapped directional controls, along with the Android and Windows binding tests.

Android's supported OS versions all expose the ICU APIs, so `auto` selects native bidi there. The Windows native option requires the combined ICU library from Windows 10 version 1903. The Rust default preserves support for earlier Windows 10 versions. Apple's CoreText exposes the direction of a shaped run, but the public SDK does not expose the pre-shaping embedding-level array this core needs to break lines independently of shaping.

### XML parser measurements

Measured December 19, 2026, with the [XML workload](../tools/layoutperformance/data/xml.tsv), which includes short markup, namespaces, flattened token content and a formula with a 4.5 KB comment. Apple used 500 calls per round and Android and Windows used 200, in five rounds and three interleaved process executions. The [machine-readable comparison](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/xml-2026-12-19.json) contains the complete results. The [hosted comparison](https://github.com/vocaro/math-motif/actions/runs/50525652286) covers both Windows architectures and Android API 31 and 35. All package-probe results matched.

Sizes are uncompressed library bytes and parse times are median individual wall times in microseconds. The last column is the largest added parse time relative to the Rust parse-plus-layout median for any formula, estimating the end-to-end cost attributable to changing the parser.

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

The native XML implementations save 44–66 KB per library. The Android adapter checks XML characters and references explicitly because the SDK pull parser can accept malformed input. The Apple reader rejects DTDs before parsing, and Windows disables DTD processing in XmlLite.

Apple and Windows have comparable end-to-end performance, so they use native XML parsing by default. The iOS token-content formula's separately timed parse-plus-layout medians differed by 21.9 percent, mostly during the layout operation whose inputs and implementation were identical. Its additional parse time accounts for 4.3 percent of the Rust combined median. On Android, the SDK parser crossed the performance threshold for the long-comment formula on all three runners. Android therefore retains the Rust XML parser by default, with the native parser available through the build override.

### Glyph ink measurements

Measured December 19, 2026, using the [glyph ink workload](../tools/layoutperformance/data/ink.tsv) with accents, stretchy glyphs, mixed glyph outlines, and a matrix. Each configuration ran three interleaved processes, five rounds in each, and 500 calls per Apple round or 200 per Android and Windows round. The [machine-readable comparison](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/baselines/ink-2026-12-19.json) includes all operations, resource measurements, and the Android geometry diagnostics. The [hosted comparison](https://github.com/vocaro/math-motif/actions/runs/50525480877) covers both Windows architectures and includes the Android geometry diagnostics.

Sizes are uncompressed library bytes and times are individual layout medians in microseconds. The final column counts differing probe results across all measured operations and threads.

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

Apple saves about 329 KB from its Rust archive and 199 KB from the stripped macOS executable. Windows saves 227–260 KB from the DLL. The native and Rust configurations matched all probe results on Apple and Windows, with comparable layout medians. Both platforms use native ink by default.

Android's native candidate saved about 208–236 KB per measured ABI, with comparable timing, but failed six of 49 geometry tests on all three runners. Even with linear and subpixel text enabled and hinting disabled, the SDK bounds changed every formula's measured geometry in the workload. The stretchy-fraction probe, for example, reported 23.590 units below the baseline with native bounds and 21.080 with Rust bounds. Its results are retained as a diagnostic comparison, and the experimental implementation can be reproduced from the [candidate commit](https://github.com/vocaro/math-motif/commit/eecf8c6e9e955ce6b31829d91d6704a98366c251). The supported Android application build uses Rust outline measurement, with its existing native fallback for images and color glyphs.

## Concurrent layout performance

Layouts share immutable font data. Each layout owns its remaining state, so callers can prepare formulas concurrently. The Rust core shapes text. On Apple platforms, CoreText handles font discovery, fallback and glyph ink measurement by default.

The release gate checks correctness and thread safety. Use the concurrency probe below to measure throughput separately.

## Concurrent layout measurements

The macOS concurrency probe measures throughput with multiple threads or processes. For individual layout latency, use the [package probe](#layouts-through-the-package).

The probe generates 40 formulas and tries each at three widths. Each process warms up with all 120 cases serially. The timed workload cycles through them four times for **480 total attempts** across workers. The 40 natural-width layouts used during generation also run outside timing. Some inputs exceed layout limits, so the probe records successful layouts and rejections separately.

Build once under ordinary heavy admission, on the Mac whose products will be measured:

```sh
qk admit -- python3 tools/layoutperformance/benchmark.py build
```

The builder temporarily copies `ContentionProbe.swift` into the test target, builds the release bundle with `-enable-testing`, then removes that copy even on a build failure. The maintained probe never joins the default test suite and adds no skipped default test. It records the library revision and tracked diff hash, probe and runner hashes, compiler, Xcode, host, and bundle.

Inspect all active build and test processes, including other checkouts, then run the already built bundle under exclusive admission:

```sh
qk admit --exclusive -- python3 tools/layoutperformance/benchmark.py run \
  --mode threads --output .build/layoutperformance/measurements/threads
```

By default the bounded matrix has three repetitions of 1, 2, 4, 6, 8, 12, and 18 workers, in forward/reverse/forward order. Each cell gets a fresh XCTest process. Workers are Foundation `Thread`s at default QoS with 8 MiB requested stacks. Per-worker storage avoids concurrent writes to Swift Array copy-on-write state. A barrier keeps worker startup outside timing.

End-to-end measurements include geometry extraction and glyph verification. Worker CPU time comes from `CLOCK_THREAD_CPUTIME_ID`. Process user and system CPU come from `getrusage`. An additional pair of thread-clock calls around every `MathLayout` initializer reports layout-only CPU, excluding the geometry/glyph oracle and result comparison. A calibration outside timing measures 1,000 clock pairs so their cost can be bounded. No sampler or debugger is attached.

The serial digest covers geometry and glyph IDs and matches every timed result to its serial reference. It excludes the process-randomized PostScript-name hash from the glyph kind. The digest is a cross-process comparison of this workload, not universal pixel conformance.

For an independent control that removes process-local sharing while keeping total timed work:

```sh
qk admit --exclusive -- python3 tools/layoutperformance/benchmark.py run \
  --mode processes --counts 1,4,18 --output .build/layoutperformance/measurements/processes
```

This launches N fresh single-worker processes, each attempting indices `process, process+N, ...` from the same 480 total attempts. Each process does its own complete 120-case warmup. A file barrier starts timing only after all warmups finish; startup and warmup are not timed. CPU totals are summed across processes. This control multiplies private warmup/cache state and process memory, so it isolates process-local sharing but cannot identify a specific shared component. Use observed load, memory state, and the separate layout-only CPU to qualify any inference.

`--mode private-inputs --counts 1,4,18` generates a separate copy of the same 120 cases for every worker outside timing while keeping the library's global font caches. This distinguishes input-buffer ownership from globally shared library/framework state.

For bounded diagnostic sampling, prefix the run with `env MATHML_PROBE_SAMPLE=1` and choose explicit worker counts. A SIGPROF handler inside this owned process records the interrupted PC and LR, then walks the frame-pointer chain to at most 128 return addresses within the worker's own stack bounds, which each worker records before timing. It also reads the worker's thread CPU clock, a single kernel trap, so each sample can be weighted by the CPU its thread used since its previous sample. The handler writes only preinitialized fixed-capacity buffers at an atomic index; it does not allocate, lock or symbolize. The main thread signals its own live workers every `MATHML_PROBE_SAMPLE_MICROSECONDS` (default 5,000), and symbols are resolved with `dladdr` after timing, so frames in system libraries resolve to their nearest exported symbol. Completed workers remain alive at a semaphore until sampling stops: their waiting samples are idle time, not evidence of a library hotspot. Sampled durations include instrumentation and are not used as benchmark speed claims. Each child writes its stacks to `CELL-CHILD.samples.json` beside its log and prints the 40 most frequent PC/LR pairs.

`attribute.py` reads those files, keeps the stacks inside `RustCore.lines`, and compares cell groups by leaf image, leaf function, library function inclusively, and the innermost library frame with the external function it called. `--leaf PATTERN` adds the nearest callers of matching leaves, such as locks or retains. For example, to rank what 18 threads spend beyond 18 processes:

```sh
python3 tools/layoutperformance/attribute.py OUTPUT/threads OUTPUT/processes \
  --cells threads-1,processes-18,threads-18 --compare threads-18 processes-18
```

Each output directory is new; existing evidence is never overwritten. Raw XCTest logs, per-cell JSON (including per-worker CPU, exact counts, and digests), load averages, and `vm_stat` snapshots remain alongside the identity. A child failure, missing result, wrong count, differing digest, or result mismatch fails the run. The fixed 480-attempt workload must match the reference digest `b8020fb37308615f`, 436 successful layouts, and 44 rejections; each serial warmup must retain 120 attempts and 109 successes. Build-source identity and compiler/runtime must still match at measurement time. The builder records the executable hash; the run also records the actual runner identity separately so later orchestration changes cannot claim the build-time runner.

To compare a candidate with its baseline, build each in its own checkout, the candidate in a worktree, and run their matrices interleaved under one exclusive admission: baseline, candidate, candidate reversed, baseline reversed, baseline, candidate, then each build's process control. Each invocation refuses to start when its checkout's tracked files differ from its build, so leave tracked files in both checkouts alone until the last cell; new untracked files are safe. Declare the acceptance bar in the driver before the first cell. Exclusive admission holds back only admitted work, not an application or a system daemon, so record the busiest processes while the matrix runs, and repeat it when such load was heavy.

Record results with their limits and the exact compiler, runtime and machine; do not compare measurements from a different Xcode or macOS as though they were reruns.

### Layouts through the package

`package_probe.py` times single layouts as an app pays for them, in the iOS simulator or on the Mac. `PackageProbe.swift` is a program of its own that calls only the package's public interface: `MathLayout` and `accessibilityDescription`, with nothing `@testable`. The builder writes a package around it under `.build/layoutperformance/package-probe`, which depends on a checkout of Math Motif by path, as an app does, and builds it in release: with `xcodebuild` for the simulator, with `swift build` for the Mac. The probe is in no test target, so neither the default suite nor the gate's simulator run ever builds it.

Build it under ordinary admission, once for each checkout to compare. `--checkout` names another checkout, such as a worktree at the baseline's commit, and `--name` what to call the build (the checkout's short revision otherwise). The builder first builds that checkout's Rust core for the platform, since a checkout without one links a release's:

```sh
qk admit --here -- python3 tools/layoutperformance/package_probe.py build --name after
qk admit --here -- python3 tools/layoutperformance/package_probe.py build \
  --checkout ../baseline --name before
```

Take a simulator from the project's pool, run the builds under exclusive admission, and give the simulator back:

```sh
device=$(qk apple simulator-pool take --device iPhone-17-Pro --runtime iOS-27-2 --purpose "layout timing")
qk admit --exclusive --here -- python3 tools/layoutperformance/package_probe.py run \
  --device "$device" --probe before --probe after \
  --output .build/layoutperformance/measurements/package
qk apple simulator-pool release --mine
```

Each run is a fresh process that `xcrun simctl spawn` starts in the simulator: three of each build by default, every second pass in reverse (before, after, after, before, before, after). The shared [formula workload](../tools/layoutperformance/data/formulas.tsv) covers small and complex expressions, tables, line breaking, mixed direction, and Unicode text. On a thread with a 512 KB stack, which is what an app's secondary thread has, and again on its main thread, the probe separately parses, lays out at 20 points, reads, and renders each formula to a white bitmap. It uses STIX Two Math and reuses the parsed tree for layout and reading and the layout for rendering. Each operation has 200 calls that are not timed, then 15 rounds of 1,000 calls by default. A round's time is its thread's CPU time, from `CLOCK_THREAD_CPUTIME_ID`, and the wall time is kept beside it. After the rounds, up to 1,000 warmed calls are timed individually to get a latency distribution without adding clock calls to the batch measurements. `--runs`, `--rounds` and `--count` change the three numbers.

The run prints the least and the median CPU time of all of a build's rounds, 45 by default, and the median and 95th percentile (nearest rank) of individual call wall times, for each thread, formula and kind of work. It fails unless every process reports the same system, stack sizes, layout sizes and readings. The new output folder keeps each process's log and rounds with the load average around it, each build's identity (checkout, revision, tracked diff hash, the core's source hash, probe and program hashes, executable sizes before and after stripping a copy, and the linked Rust archive's size and hash), the host's, and `summary.json`, which adds each run's own median, batch wall median and the build sizes. Rebuild an older probe to collect the individual timings. Its `simulator` entry names the device and the runtime's exact build.

`--platform macos` builds and runs the same probe on the Mac, with no `--device`.

It does not time a physical iOS device: a bare program cannot be started on one, where it would need an app around it, signed and installed. The process is not an app either: it has no run loop and no bundle. For iOS its main thread is linked with the 1 MB that an app's has, where a command-line program's would have 8 MB, as the Mac build's does; each row records what its thread had as `stackBytes`.

### Rank the hotspots

`sample_probe.py` runs a macOS build of the package probe in a loop under the system's `sample` tool and ranks its call stacks. Build the probe with the [pipeline workload](../tools/layoutperformance/data/pipeline.tsv), then sample it under exclusive admission:

```sh
qk admit --here -- python3 tools/layoutperformance/package_probe.py build \
  --platform macos --workload tools/layoutperformance/data/pipeline.tsv --name after
qk admit --exclusive --here -- python3 tools/layoutperformance/sample_probe.py \
  --probe after --work pipeline --output .build/layoutperformance/measurements/profile
```

`--work pipeline` repeats parsing, layout, drawing and the accessibility description of every formula. `--work font` lays out the first formula with a font the package has not loaded, on every pass. `--seconds` sets the sampling time, 10 by default, and `--top` how many lines of each ranking to print. The new output folder keeps `call-graph.txt` and `ranking.json`: the samples of each stage, of each function with what it calls (`inclusive`), of the innermost function of the probe with what it called outside (`innermost`), and of the function that was running (`leaves`). The compiler inlines small functions into their callers, which then have their samples.

A profile finds what to change. Measure the change itself with paired builds and the interleaved runner:

```sh
qk admit --exclusive --here -- python3 tools/layoutperformance/package_probe.py run \
  --platform macos --probe before --probe after --runs 4 --rounds 5 --count 200 \
  --output .build/layoutperformance/measurements/pipeline
```

Build every probe of a comparison from the same `PackageProbe.swift` and workload.

### Android and Windows package baselines

The [platform baseline workflow](../.github/workflows/platform-baseline.yml) builds the release Android AAR with all three ABIs and the x64 and ARM64 Windows DLLs, then runs the Kotlin, C++, and C# package probes. The shared workload is read from the same file and uses the pinned STIX Two Math font. The hosted Android run uses an x86_64 emulator. All package probes use 200 calls per round, five rounds, and three fresh executions for the baseline; to run Apple with the same counts, pass `--count 200 --rounds 5 --runs 3` to its runner.

The workflow retains `summary.json`, the build and host identities, the artifact sizes and SHA-256 hashes, and each raw report. Android's AAR size includes all ABIs, and the inventory records each native library's size separately. Windows records the native DLL, the C++ probe, and the managed library and C# probe. Apple records its static archive and both stripped and unstripped probe sizes. These sizes have different packaging boundaries; compare a platform's subsequent builds against its own baseline. Timing on different host machines, a VM, or an emulator is likewise not directly comparable across platforms. Mixed-direction text may use different installed fallback fonts.

`platform_probe.py` runs an already-built package probe three times, or the requested number, rejects incomplete reports and changes in results between runs, and writes its data to a new output directory. The Windows C++ probe is enabled by `-DMATH_MOTIF_BUILD_PROBE=ON` in CMake, and the C# test program accepts `--probe FORMULAS FONT COUNT ROUNDS`. The Android instrumentation probe is enabled with `-PperformanceProbe` for a release build and `-e performanceProbe true` when launched. See the workflow for complete build and invocation commands.

For an interleaved comparison, `platform_probe.py --compare BUILDS.json` accepts a JSON array of builds with a distinct `name`, a `command` argument array, an `artifacts` map from labels to files, and optional `env` overrides. Each command starts a fresh probe process. On Android it can first install the build's instrumentation APK. Every second pass reverses the build order, and results are checked across both configurations before summarizing the measurements.

For a focused encoding comparison, build two named Apple probes with `--workload tools/layoutperformance/data/encoding.tsv`, once with `MATH_MOTIF_ENCODINGS=native` and once with `MATH_MOTIF_ENCODINGS=rust`, then use the normal interleaved runner. Windows probes accept the same workload path as an argument. Android's instrumentation argument `workload=encoding.tsv` selects it, and the collector takes `--workload tools/layoutperformance/data/encoding.tsv`.

The probes record the first invocation of every operation as well as warmed timings, resident and peak resident process memory before and after the workload, and the wall time of a fixed number of layouts with one and four workers. The first invocation of the first formula includes the package's initial work, but does not include launching the process or, on Android, constructing the asset font. Later first-invocation samples can benefit from the process's shared caches. Concurrent timings include worker scheduling; each worker checks that the width it gets is unchanged. `stackBytes` is zero on platforms where the probe does not measure its thread's stack. The separate concurrent probe above continues to measure the Apple layout engine's scaling in more detail.

[Documentation index](../README.md#documentation)
