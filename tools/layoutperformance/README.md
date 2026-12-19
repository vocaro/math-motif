# Concurrent layout measurements

This probe measures how layout throughput scales when many threads or processes prepare layouts at once.

There are 40 generated formulas, each tried at three widths: 120 cases. A process first attempts
all 120 serially, outside timing, then its workers attempt **480 cases total**, cycling through
the cases four times. It does not attempt each of the 120 cases 480 times. Invalid random
formulas can be rejected: output distinguishes attempts, successful layouts, and rejections.
Generating the 40 formulas also performs 40 natural-width layout attempts outside timing.
This probe runs on the Mac alone. What an app pays for one layout, on the Mac or in the iOS simulator,
is a second probe's to time: see [Layouts through the package](#layouts-through-the-package) below.

The reference digest and counts are the Rust core's. Of the 120 cases it refuses 11, and the Swift engine
that it replaced refused 10: one long text is close to the work limit at every width, and passes it at
one with the font's script forms. On 2026-12-17 the 120 took 2.3 s of CPU with the core and 1.3 s with the
Swift engine. Most are faster with the core; the two slowest, long texts broken into rows, take up to
three times as long.

Build once under ordinary heavy admission, on the Mac whose products will be measured:

```sh
qk admit -- python3 tools/layoutperformance/benchmark.py build
```

The builder temporarily copies `ContentionProbe.swift` into the test target, builds the release
bundle with `-enable-testing`, then removes that copy even on a build failure. The maintained
probe never joins the default test suite and adds no skipped default test. It records the
library revision and tracked diff hash, probe and runner hashes, compiler, Xcode, host, and bundle.

Inspect all active build and test processes, including other checkouts, then run the already
built bundle under exclusive admission:

```sh
qk admit --exclusive -- python3 tools/layoutperformance/benchmark.py run \
  --mode threads --output .build/layoutperformance/measurements/threads
```

By default the bounded matrix has three repetitions of 1, 2, 4, 6, 8, 12, and 18 workers, in
forward/reverse/forward order. Each cell gets a fresh XCTest process. Workers are Foundation
`Thread`s at default QoS with 8 MiB requested stacks. Per-worker storage avoids concurrent writes
to Swift Array copy-on-write state. A ready/start barrier replaces the original probe's fixed
sleep, so worker startup is outside the measured region.

The comparable end-to-end measurement includes geometry extraction and glyph verification, as
the original probe does. Summed worker CPU comes from `CLOCK_THREAD_CPUTIME_ID`; process user and
system CPU come from `getrusage`. An additional pair of thread-clock calls around every
`MathLayout` initializer reports layout-only CPU, excluding the geometry/glyph oracle and result
comparison. A calibration outside timing measures 1,000 clock pairs so their cost can be bounded.
No sampler or debugger is attached.

The serial digest covers geometry and glyph IDs and matches every timed result to its serial
reference. Like the preserved probe, it excludes the process-randomized PostScript-name hash
from the glyph kind. The digest is a cross-process comparison of this workload, not universal
pixel conformance.

For an independent control that removes process-local sharing while keeping total timed work:

```sh
qk admit --exclusive -- python3 tools/layoutperformance/benchmark.py run \
  --mode processes --counts 1,4,18 --output .build/layoutperformance/measurements/processes
```

This launches N fresh single-worker processes, each attempting indices `process, process+N, ...`
from the same 480 total attempts. Each process does its own complete 120-case warmup. A file
barrier starts timing only after all warmups finish; startup and warmup are not timed. CPU totals
are summed across processes. This control multiplies private warmup/cache state and process
memory, so it isolates process-local sharing but cannot identify a specific shared component.
Use observed load, memory state, and the separate layout-only CPU to qualify any inference.

`--mode private-inputs --counts 1,4,18` generates a separate copy of the same 120 cases for
every worker outside timing while keeping the library's global font caches. This distinguishes
input-buffer ownership from globally shared library/framework state.

For bounded diagnostic sampling, prefix the run with `env MATHML_PROBE_SAMPLE=1` and choose
explicit worker counts. A SIGPROF handler inside this owned process records the interrupted PC
and LR, then walks the frame-pointer chain to at most 128 return addresses within the worker's
own stack bounds, which each worker records before timing. It also reads the worker's thread CPU
clock, a single kernel trap, so each sample can be weighted by the CPU its thread used since its
previous sample. The handler writes only preinitialized fixed-capacity buffers at an atomic
index; it does not allocate, lock or symbolize. The main thread signals its own live workers
every `MATHML_PROBE_SAMPLE_MICROSECONDS` (default 5,000), and symbols are resolved with `dladdr`
after timing, so frames in system libraries resolve to their nearest exported symbol. Completed
workers remain alive at a semaphore until sampling stops: their waiting samples are idle time,
not evidence of a library hotspot. Sampled durations include instrumentation and are not used as
benchmark speed claims. Each child writes its stacks to `CELL-CHILD.samples.json` beside its log
and prints the 40 most frequent PC/LR pairs.

`attribute.py` reads those files, keeps the stacks inside `RustCore.lines`, and compares cell
groups by leaf image, leaf function, library function inclusively, and the innermost library
frame with the external function it called. `--leaf PATTERN` adds the nearest callers of
matching leaves, such as locks or retains. For example, to rank what 18 threads spend beyond 18
processes:

```sh
python3 tools/layoutperformance/attribute.py OUTPUT/threads OUTPUT/processes \
  --cells threads-1,processes-18,threads-18 --compare threads-18 processes-18
```

Each output directory is new; existing evidence is never overwritten. Raw XCTest logs, per-cell
JSON (including per-worker CPU, exact counts, and digests), load averages, and `vm_stat` snapshots
remain alongside the identity. A child failure, missing result, wrong count, differing digest,
or result mismatch fails the run. The fixed 480-attempt workload must retain its historical digest
`b8020fb37308615f`, 436 successful layouts, and 44 rejections; each serial warmup must retain
120 attempts and 109 successes. Build-source identity and compiler/runtime must still match at
measurement time. The builder records the executable hash; the run also records the actual
runner identity separately so later orchestration changes cannot claim the build-time runner.

To compare a candidate with its baseline, build each in its own checkout, the candidate in a
worktree, and run their matrices interleaved under one exclusive admission: baseline, candidate,
candidate reversed, baseline reversed, baseline, candidate, then each build's process control.
Earlier comparisons of a row cache, token lines and a sized-font memo worked this way. Each
invocation refuses to start when its checkout's tracked files differ from its build, so leave
tracked files in both checkouts alone until the last cell; new untracked files are safe. Declare
the acceptance bar in the driver before the first cell. Exclusive admission holds back only
admitted work, not an application or a system daemon, so record the busiest processes while the
matrix runs, and repeat it when such load was heavy.

Record results with their limits and the exact compiler, runtime and machine; do not compare
measurements from a different Xcode or macOS as though they were reruns.

## Layouts through the package

`package_probe.py` times single layouts as an app pays for them, in the iOS simulator or on the Mac.
`PackageProbe.swift` is a program of its own that calls only the package's public interface:
`MathLayout` and `accessibilityDescription`, with nothing `@testable`. The builder writes a package
around it under `.build/layoutperformance/package-probe`, which depends on a checkout of MathML Motif
by path, as an app does, and builds it in release: with `xcodebuild` for the simulator, with
`swift build` for the Mac. The probe is in no test target, so neither the default suite nor the
gate's simulator run ever builds it.

Build it under ordinary admission, once for each checkout to compare. `--checkout` names another
checkout, such as a worktree at the baseline's commit, and `--name` what to call the build (the
checkout's short revision otherwise). The builder first builds that checkout's Rust core for the
platform, since a checkout without one links a release's:

```sh
qk admit --here -- python3 tools/layoutperformance/package_probe.py build --name after
qk admit --here -- python3 tools/layoutperformance/package_probe.py build \
  --checkout ../baseline --name before
```

Take a simulator from the project's pool, run the builds under exclusive admission, and give the
simulator back:

```sh
device=$(qk simulator-pool take --device iPhone-17-Pro --runtime iOS-27-2 --purpose "layout timing")
qk admit --exclusive --here -- python3 tools/layoutperformance/package_probe.py run \
  --device "$device" --probe before --probe after \
  --output .build/layoutperformance/measurements/package
qk simulator-pool release --mine
```

Each run is a fresh process that `xcrun simctl spawn` starts in the simulator: three of each build
by default, every second pass in reverse (before, after, after, before, before, after). The shared
[formula workload](data/formulas.tsv) covers small and complex expressions, tables, line breaking,
mixed direction, and Unicode text. On a thread with a 512 KB stack, which is what an app's secondary
thread has, and again on its main thread, the probe separately parses, lays out at 20 points, reads,
and renders each formula to a white bitmap. It uses STIX Two Math and reuses the parsed tree for layout
and reading and the layout for rendering. Each operation has 200 calls that are not timed, then
15 rounds of 1,000 calls by default. A round's time is its
thread's CPU time, from `CLOCK_THREAD_CPUTIME_ID`, and the wall time is kept beside it. After the
rounds, up to 1,000 warmed calls are timed individually to get a latency distribution without adding
clock calls to the batch measurements. `--runs`, `--rounds` and `--count` change the three numbers.

The run prints the least and the median CPU time of all of a build's rounds, 45 by default, and the
median and 95th percentile (nearest rank) of individual call wall times, for each thread, formula
and kind of work. It fails unless every process reports the same system, stack sizes, layout
sizes and readings. The new output folder keeps each process's log and rounds with the load average
around it, each build's identity (checkout, revision, tracked diff hash, the core's source hash,
probe and program hashes, executable sizes before and after stripping a copy, and the linked
Rust archive's size and hash), the host's, and `summary.json`, which adds each run's own median,
batch wall median and the build sizes. Rebuild an older probe to collect the individual timings. Its
`simulator` entry names the device and the runtime's exact build.

`--platform macos` builds and runs the same probe on the Mac, with no `--device`.

It does not time a physical iOS device: a bare program cannot be started on one, where it would need an app
around it, signed and installed. The process is not an app either: it has
no run loop and no bundle. For iOS its main thread is linked with the 1 MB that an app's has, where
a command-line program's would have 8 MB, as the Mac build's does; each row records what its thread
had as `stackBytes`.

## Android and Windows package baselines

The first measurements are recorded in [platform baselines](../../doc/platform-baselines.md).

The [platform baseline workflow](../../.github/workflows/platform-baseline.yml) builds the release
Android AAR with all four ABIs and the x64 and ARM64 Windows DLLs, then runs the Kotlin, C++, and C#
package probes. The shared workload is read from the same file and uses the pinned STIX Two Math
font. The hosted Android run uses an x86_64 emulator. All package probes use 200 calls per round,
five rounds, and three fresh executions for the baseline; to run Apple with the same counts, pass
`--count 200 --rounds 5 --runs 3` to its runner.

The workflow retains `summary.json`, the build and host identities, the artifact sizes and SHA-256
hashes, and each raw report. Android's AAR size includes all ABIs, and the inventory records each
native library's size separately. Windows records the native DLL, the C++ probe, and the managed
library and C# probe. Apple records its static archive and both stripped and unstripped probe sizes.
These sizes have different packaging boundaries; compare a platform's subsequent builds against
its own baseline. Timing on different host machines, a VM, or an emulator is likewise not directly
comparable across platforms. Mixed-direction text may use different installed fallback fonts.

`platform_probe.py` runs an already-built package probe three times, or the requested number,
rejects incomplete reports and changes in results between runs, and writes its data to a new output
directory. The Windows C++ probe is enabled by `-DMATHML_MOTIF_BUILD_PROBE=ON` in CMake, and the C#
test program accepts `--probe FORMULAS FONT COUNT ROUNDS`. The Android instrumentation probe is
enabled with `-PperformanceProbe` for a release build and `-e performanceProbe true` when launched.
See the workflow for complete build and invocation commands.

For an interleaved comparison, `platform_probe.py --compare BUILDS.json` accepts a JSON array of
builds with a distinct `name`, a `command` argument array, an `artifacts` map from labels to files,
and optional `env` overrides. Each command starts a fresh probe process. On Android it can first
install the build's instrumentation APK. Every second pass reverses the build order, and results
are checked across both configurations before summarizing the measurements.

For a focused encoding comparison, build two named Apple probes with `--workload
tools/layoutperformance/data/encoding.tsv`, once with `MATHML_MOTIF_ENCODINGS=native` and once with
`MATHML_MOTIF_ENCODINGS=rust`, then use the normal interleaved runner. Windows probes accept the
same workload path as an argument. Android's instrumentation argument `workload=encoding.tsv`
selects it, and the collector takes `--workload tools/layoutperformance/data/encoding.tsv`.

The probes record the first invocation of every operation as well as warmed timings, resident and
peak resident process memory before and after the workload, and the wall time of a fixed number of
layouts with one and four workers. The first invocation of the first formula includes the package's
initial work, but does not include launching the process or, on Android, constructing the asset font.
Later first-invocation samples can benefit from the process's shared caches. Concurrent timings
include worker scheduling; each worker checks that the width it gets is unchanged.
`stackBytes` is zero on platforms where the probe does not measure its thread's stack. The separate
concurrent probe above continues to measure the Apple layout engine's scaling in more detail.
