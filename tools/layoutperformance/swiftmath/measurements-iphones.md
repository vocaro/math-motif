# SwiftMath comparison on physical iPhones

The same [UIKit comparison app](README.md#run-on-an-iphone-or-ipad) and signed Release binary used for the [iPad Air study](measurements-ipad-m3.md) ran on two physical iPhones. Math Motif revision `a9e632ae14432c015ca7cd8691b44f6d1ec62ba8`, SwiftMath revision `c4e9bd8c572266dfde749673e0119548ff25face`, and 28-point Latin Modern Math bytes (SHA-256 `6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f`) were identical for both devices.

| Device | Identifier | iOS | Scale | Battery | Power |
| --- | --- | --- | ---: | ---: | --- |
| iPhone 17 Pro Max | iPhone18,2 | 27.2.1 (24B156) | 3 | 95% | Charging |
| Second iPhone | iPhone19,4 | 27.2.1 (24B91034) | 3 | 100% | Unplugged |

Both devices reported nominal thermal state before and after both timed processes, and Low Power Mode was off. The phones were reserved separately in Queuekeeper, with notifications silenced via the owner's shortcut on the Pro Max and manually enabled Do Not Disturb on the second iPhone. Both visual comparisons rendered all nine formulas successfully through both engines, and drew [the same image](comparison-ios.png) as the iPad. It crops the same region from both rasters at original scale. Inline addition matched exactly; the quadratic formula was closely comparable, with a 3.8% width difference. The other seven cases differ visibly in script position, radical geometry, delimiter placement, matrix gaps, integral limits, or fraction sizing and were excluded from timing.

On each phone, two fresh Release app processes alternated which engine ran first. Each warmed stage had ten warm-up iterations, 200 retained iterations per formula and engine in each process, and 400 pooled samples per formula, stage, and engine. The opposite-order runs were separated by at least 15 seconds. The phones were measured sequentially. The Mac was running unrelated build work, but the timings were generated entirely inside the phone processes; the Mac only launched the apps and retrieved the JSON output. Unlike the iPad study, exclusive Mac admission was not used. Neither study measures full-view compositing or frame scheduling. Cold first-call data are included in the raw reports (two observations per formula) but excluded from these warmed statistics.

## Results

For each device, values are median / 95th percentile in microseconds. SwiftMath uses the public label API, whose parse and layout stages include label-state operations; Math Motif uses a standalone parser and reusable layout.


### iPhone 17 Pro Max

Raw data: [Math Motif first](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/iphone-17-pro-max/motif-first.json), [SwiftMath first](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/iphone-17-pro-max/swiftmath-first.json), [visual geometry](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/iphone-17-pro-max/visual.json).

| Formula | Stage | Math Motif p50 / p95 | SwiftMath p50 / p95 |
| --- | --- | ---: | ---: |
| Inline addition | Parse / set label | 0.88 / 2.04 | 1.92 / 3.54 |
| Inline addition | Layout / label layout | 27.00 / 58.79 | 31.90 / 57.04 |
| Inline addition | Draw | 2.08 / 4.04 | 2.04 / 3.71 |
| Inline addition | Render | 28.62 / 61.79 | 34.62 / 61.79 |
| Inline addition | Redraw | 1.71 / 3.00 | 1.67 / 3.00 |
| Quadratic | Parse / set label | 2.42 / 3.29 | 7.08 / 7.79 |
| Quadratic | Layout / label layout | 55.29 / 77.29 | 233.29 / 251.71 |
| Quadratic | Draw | 4.79 / 6.62 | 7.33 / 8.12 |
| Quadratic | Render | 63.50 / 89.04 | 244.62 / 264.50 |
| Quadratic | Redraw | 4.29 / 5.96 | 5.67 / 6.21 |

### Second iPhone (iPhone19,4)

Raw data: [Math Motif first](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/iphone19-4/motif-first.json), [SwiftMath first](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/iphone19-4/swiftmath-first.json), [visual geometry](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/swiftmath/evidence/iphone19-4/visual.json).

| Formula | Stage | Math Motif p50 / p95 | SwiftMath p50 / p95 |
| --- | --- | ---: | ---: |
| Inline addition | Parse / set label | 0.62 / 1.88 | 1.23 / 2.71 |
| Inline addition | Layout / label layout | 21.08 / 48.42 | 21.52 / 42.38 |
| Inline addition | Draw | 1.44 / 3.50 | 1.40 / 2.88 |
| Inline addition | Render | 22.21 / 51.58 | 23.54 / 45.92 |
| Inline addition | Redraw | 1.31 / 2.54 | 1.25 / 2.46 |
| Quadratic | Parse / set label | 2.04 / 2.62 | 5.69 / 7.21 |
| Quadratic | Layout / label layout | 51.38 / 67.17 | 192.25 / 230.33 |
| Quadratic | Draw | 4.38 / 5.58 | 6.00 / 7.25 |
| Quadratic | Render | 58.67 / 76.38 | 200.90 / 240.88 |
| Quadratic | Redraw | 3.79 / 5.08 | 4.58 / 5.58 |

## Interpretation

On the iPhone 17 Pro Max, median end-to-end formula render took 1.21 times as long in SwiftMath for inline addition, and 3.85 times as long for quadratic. On iPhone19,4, the ratios were 1.06 and 3.42. Inline-add redraw and draw times were nearly equal on both phones, and the p95 inline-add render time was essentially equal on Pro Max and modestly higher for Math Motif on iPhone19,4. These differences are specific to the two comparable formula workloads and the pinned public API paths. Raw results for each phone remain separate from one another and from the iPad measurements because hardware, OS build, and battery state differ.

Reproduce the summary for each device independently, with the raw reports from the commit that has them:

```sh
records=$(mktemp -d)
git archive b3ba3aa tools/layoutperformance/swiftmath/evidence | tar -x -C "$records"
python3 tools/layoutperformance/swiftmath/summarize.py "$records"/tools/layoutperformance/swiftmath/evidence/iphone-17-pro-max/*-first.json
python3 tools/layoutperformance/swiftmath/summarize.py "$records"/tools/layoutperformance/swiftmath/evidence/iphone19-4/*-first.json
```
