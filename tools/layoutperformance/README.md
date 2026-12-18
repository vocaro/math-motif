# Concurrent layout measurements

This probe measures how layout throughput scales when many threads or processes prepare layouts at once.

There are 40 generated formulas, each tried at three widths: 120 cases. A process first attempts
all 120 serially, outside timing, then its workers attempt **480 cases total**, cycling through
the cases four times. It does not attempt each of the 120 cases 480 times. Invalid random
formulas can be rejected: output distinguishes attempts, successful layouts, and rejections.
Generating the 40 formulas also performs 40 natural-width layout attempts outside timing.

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
