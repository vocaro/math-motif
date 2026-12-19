# Platform performance and binary-size baseline

Measured on December 19, 2026, from the production implementation at `fe4d6e1` with the package
probes at `81a463d`, using the production backend configuration of `fe4d6e1`. All probes
use the same [six-formula workload](../tools/layoutperformance/data/formulas.tsv) at 20 units,
with STIX Two Math. The Android and Windows test font is pinned by `scripts/fetch-test-fonts.sh`.
The platform chooses fallback fonts where STIX Two Math does not have a glyph.

Each probe ran three times, with five rounds of 200 calls for each operation, plus 200 individual
warmed observations per process. The [measurement runbook](../tools/layoutperformance/README.md)
describes the procedure and limitations. Apple runs used Queuekeeper exclusive admission. Android
and Windows hosted results are available in the [platform baseline workflow artifacts](https://github.com/vocaro/mathml-motif/actions/runs/50514908392).
The local reports are in `.build/layoutperformance/measurements/baseline-fe4d6e1-full-*`, and the
downloaded hosted reports in `.build/layoutperformance/measurements/hosted-50514908392`.
The [machine-readable baseline](../tools/layoutperformance/baselines/2026-12-19.json) retains the
per-formula summaries, resource measurements, host and build identities, and artifact sizes and hashes.

## Binary size

All sizes in this table are bytes. The Apple package links a static archive into its application's
executable. The Android AAR is a compressed distribution containing four native libraries. The
Windows DLL is shared by the C++ and C# bindings. Use the corresponding size from the same platform
and build configuration when evaluating a replacement backend.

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

The Apple static archive includes code the final application linker may discard. Android's build
already strips the native libraries; its AAR includes the production library and JNI classes, and
the test fonts belong to instrumentation assets. Windows uses the release DLL produced by the
dedicated library package build.

## Warm layout and bitmap rendering latency

Numbers are median / 95th-percentile individual wall time in microseconds (µs) from the main
thread or Android instrumentation thread. The probes retain the batch CPU and wall times as well.
These are platform-specific baselines; each future backend comparison should use the same machine,
OS, fonts, workloads and release settings, with the builds interleaved under exclusive admission
where available.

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

The Windows bitmap path creates a WIC bitmap and Direct2D render target per call, initializes COM
as needed, and copies the resulting pixels. Its timing includes those operations. The public API
can also draw into a host's existing render target, an operation to measure separately when
investigating this cost. The high hosted and simulator percentiles warrant interleaved repetitions
before choosing a default based on performance.

## First layout, memory and concurrent throughput

The following are medians of three runs. First-layout time is for the first layout in the process
(Apple's 512 KB worker thread, which runs before its main thread), after acquiring the style and
parsing the first formula. Resident and peak memory are whole-process measurements including the
host runtime. Layout throughput uses the whole workload with 1,200 layouts total, checking widths
on one or four workers. Thread scheduling and runtime collection overhead are included.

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

On the ARM64 Android emulator the four-worker measurement was slower than one worker, whereas the
x86_64 emulator scaled in this run. This is a starting point for further investigation of native
callbacks, allocation and scheduling costs; repeat the measurement before attributing the difference
to any one component. The instrumentation process's peak includes the repeated bitmap allocations
and its runtime.

## Correctness across the measured configurations

The spoken readings of all six formulas match exactly across the four language bindings. The
layout width, ascent and descent of five of the six agree to the probe's three decimal places
on all platforms. The mixed-direction formula uses platform-dependent system fallback fonts; its
widths are 195.370 (Apple), 203.927 (Android), and 209.005 (Windows), with identical heights.
Every probe verified that results were identical across repeats on its own platform, including the
concurrent layout measurements.

These baselines cover production application-library builds, with `fontique` and `encoding_rs`
disabled. The next experiments should measure the effect of replacing each eligible Rust component
by building the two alternatives against this workload and adding targeted inputs that exercise
that particular component (for example, non-Unicode XML for the encoding backend).

[Documentation index](../README.md#documentation)
