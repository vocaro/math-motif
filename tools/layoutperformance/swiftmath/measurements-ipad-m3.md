# SwiftMath comparison on iPad Air (M3)

The UIKit comparison app ran on a physical 13-inch iPad Air (M3, `iPad15,5`) running iPadOS 27.2.1 (24B156), with screen scale 2, at 85% battery and charging. Low Power Mode was off, and the system reported nominal thermal state before and after each process. The app used Math Motif commit `a9e632ae14432c015ca7cd8691b44f6d1ec62ba8`, SwiftMath commit `c4e9bd8c572266dfde749673e0119548ff25face`, and the same 28-point Latin Modern Math font bytes (SHA-256 `6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f`).

The [visual report](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/ipad-air-m3/visual.json) contains geometry for nine formulas through both engines. All 18 renderings succeeded. [The comparison image](comparison-ios.png) crops both rasters to the same region at their original scale. Inline addition matched exactly and the quadratic formula had closely comparable typography, with a 3.8% width difference. The other seven cases were excluded from timing because of differences in script position, delimiter or radical geometry, matrix gaps, integral limits, or fraction sizing. This is a comparison of two specific workloads and their public API paths.

Two fresh Release app processes were launched under one exclusive Queuekeeper admission, the first with Math Motif first and the second with SwiftMath first. Each case and engine had 10 warm-up iterations and 200 retained iterations per warmed stage per process. The processes were separated by at least 15 seconds. The app used identical bitmap-backed Core Graphics targets and preserved matching baseline placement without measuring window compositing. The first observation per formula includes the engine's setup and initial drawing in that process. Only the first formula in either engine has cold engine caches, so the first-sample statistics are descriptive and are not evidence of a startup distribution.

## Results

All figures are microseconds. Each warmed median and 95th percentile aggregates 400 samples across the two processes. The parse and layout columns for SwiftMath include its public label state updates. Math Motif uses a standalone parsed node and layout. See the [raw Math Motif-first report](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/ipad-air-m3/motif-first.json) and [raw SwiftMath-first report](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/ipad-air-m3/swiftmath-first.json) for all individual timings and geometry.

| Formula | Stage | Math Motif p50 / p95 | SwiftMath p50 / p95 |
| --- | --- | ---: | ---: |
| Inline addition | Parse / set label | 0.67 / 1.29 | 1.81 / 2.58 |
| Inline addition | Layout / label layout | 20.25 / 37.83 | 30.98 / 43.25 |
| Inline addition | Draw | 1.50 / 2.79 | 1.90 / 2.67 |
| Inline addition | Render | 22.81 / 42.38 | 33.60 / 46.71 |
| Inline addition | Redraw | 1.29 / 2.42 | 1.54 / 2.21 |
| Quadratic | Parse / set label | 2.88 / 3.50 | 8.25 / 9.38 |
| Quadratic | Layout / label layout | 66.79 / 83.50 | 246.00 / 273.96 |
| Quadratic | Draw | 5.58 / 7.00 | 7.88 / 9.25 |
| Quadratic | Render | 76.67 / 95.83 | 258.25 / 289.00 |
| Quadratic | Redraw | 5.17 / 6.50 | 6.06 / 6.88 |

On this iPad, median end-to-end formula rasterization took 1.47 and 3.37 times as long in SwiftMath for inline addition and quadratic respectively. The smaller redraw difference is consistent with reusing each engine's prebuilt display representation. These observations apply to this device, the pinned revisions, and the two visually comparable formulas. Full-view update and animation performance require separate tests.

Reproduce the runs with the [iOS build and device instructions](README.md#run-on-an-iphone-or-ipad) and the same case selection. To summarize the recorded runs again, take the raw reports from the commit that has them:

```sh
records=$(mktemp -d)
git archive b3ba3aa tools/layoutperformance/swiftmath/evidence | tar -x -C "$records"
python3 tools/layoutperformance/swiftmath/summarize.py "$records"/tools/layoutperformance/swiftmath/evidence/ipad-air-m3/*-first.json
```
