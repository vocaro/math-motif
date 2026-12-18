# Gate bounds

The lanes, their commands and timeouts are in [queuekeeper.json](../queuekeeper.json) and
[scripts/gate.py](../scripts/gate.py). Maintainers run them through
[Queuekeeper](https://github.com/vocaro/queuekeeper); contributors only need the commands in
[CONTRIBUTING.md](../CONTRIBUTING.md). This page explains why each time bound is what it is.
The times are from Apple silicon Macs running macOS 27 and Xcode 27, built from cold or warm
caches, and are a guide, not a promise.

## Why every test is `@MainActor`

Every test runs on the main thread's 8 MB stack, as under XCTest. On a 512 KB cooperative
thread, where Swift Testing otherwise runs it, freeing the deepest test trees overflowed the
stack and ended the run.

## The iOS runtime pin

The gate selects one iOS runtime deliberately (iOS 27.2, not the seeds that share its version
number) so that every run uses the same simulator. The package's iOS 27.0 deployment target is
unchanged.

## Bounds

- **Per-test limit, 600 s.** Chosen, not measured. The whole gate, one lane at a time, took
  about 850 s from cold builds, so no single test comes near it.
- **Each lane's `timeout`.** A backstop for a hang the per-test limit cannot see, such as a build
  that stops answering. Each is more than twice its lane's longest passing run on the slowest
  machine measured. The suites took roughly 280 to 660 s for the debug lane, 60 to 390 s for the
  optimized lane and 280 to 700 s for the iOS lane on a quiet machine, and about twice that on
  a loaded one, so the whole gate and the iOS lane have 3000 s, the debug lane 2400 s and the
  optimized lane 2100 s. The iOS lane's limit also leaves a hung test its 600 s first.
- **The Rust core lane, 2100 s.** It runs the same tests as the optimized suite, whose longest
  pass beside other work took three times as long as the core's own tests.
- **The `docs` lane, 10 s.** The checker takes about half a second; the rest is room for host load.
- **The `gate-corpus` lane, 310 s.** A cold pass over the pinned 100 OpenStax and 296 SRE cases took
  about 150 s on the slower machine; warm runs take a few seconds. The lane reads cached sources;
  downloads and first-time Chromium setup belong to `provision`.
- **The `provision` lane, 40 s.** From empty caches it measured about 15 to 20 s: it creates the
  virtual environments, fetches the 17 pinned corpus source files and the locked packages, and
  downloads Chromium.
- **The gate's 8-minute warning budget.** With warm build products the unchanged gate held the
  machine for 250 to 430 s and passed all 2,515 tests. Eight minutes rounds above the slowest
  warm run. These times exclude waiting for admission, provisioning and transfer.
- **Parallelism.** The gate group runs its lanes at once, with two jobs for every build, one test
  process per suite, one test at a time, and no parallel testing on iOS. These were chosen, not
  measured against other settings, because the hosts were too busy and uneven to compare.
- **External-validation lanes.** The `external-debug` and `external-release` filter selects six
  tests, and both lanes run at once.

## Remaining waits

No test holds a wall-clock limit that a busy host can break. The complexity guards compare the
thread CPU time of a larger input with a smaller one's, which leaves out time spent waiting for a
core. The remaining waits only bound a hang, far above what a quiet host takes: two minutes for a
Chromium case that draws in a fraction of a second, for example.
