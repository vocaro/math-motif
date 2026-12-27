# Redmi 13 physical Android measurement

The [comparison harness](README.md) ran on a physical Xiaomi Redmi 13 (model 24040RN64Y, MediaTek MT6768, ARM64) running Android 16 (API 36), build `Redmi/moon_eea/moon:16/BP2A.250605.031.A3/OS3.0.3.0.WNTEUXM:user/release-keys`, physical display density 440 dpi. Both release APKs use the same pinned Latin Modern Math font at 40 device pixels. The [artifact manifest](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/androidmath/results-redmi13/manifest.json) records the exact Math Motif revision `1a400d3dd129e2125e3a021af6552b4faea0a316`, AndroidMath revision `170d8e373f3a345727ef1ada2ec34907de1fa1c8` and AAR/APK hashes. The Math Motif native source and Android binding source have no changes between the recorded artifact revision and the benchmark checkout.

Queuekeeper reserved the physical phone over USB and silenced notifications with Do Not Disturb. The [verified run record](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/androidmath/results-redmi13/queuekeeper-run.json) reports exit 0 and zero notifications. The accepted run took place from 2026-12-20T14:52:52 to 2026-12-20T14:56:00 UTC on December 20, 2026. USB charging was active throughout. Battery level ranged from 29% to 31%, battery temperature from 31.0 to 32.0 °C, and every before/after Android thermal-service status was 0. Refresh-rate setting was unset (`null`); the runner recorded the physical density and timestamps. Neither engine measured display compositing. An earlier complete six-round series was classified unmeasured by Queuekeeper upon a system Find Device notification. Those samples are excluded from the following results. No Android security settings were changed.

## Untimed visual review

![Physical Android direct and view renderings for all nine formulas](visual-redmi13.png)

Both engines rendered all nine formulas. The geometry matched the previous emulator visual check. Inline addition has identical dimensions. The quadratic and radical have similar visible layout, with the modest spacing differences recorded below; they are suitable for separate like-for-like comparisons. The remaining formulas differ materially in geometry or placement and were excluded before any timing. Direct and view images use original 40-pixel font scale.

| Formula | Math Motif width × height (px) | AndroidMath width × height (px) | Observation |
| --- | ---: | ---: | --- |
| inline-add | 91.78 × 29.96 | 91.78 × 29.96 | Identical geometry; comparable. |
| quadratic | 288.41 × 100.32 | 278.52 × 101.84 | Comparable fraction and radical placement; Motif is 3.6% wider. |
| nested-fraction | 99.84 × 104.74 | 84.91 × 104.82 | Wider numerator and denominator spacing; excluded. |
| radical | 155.17 × 49.60 | 148.02 × 49.60 | Comparable degree and radical structure; Motif is 4.8% wider. |
| scripts | 82.60 × 57.72 | 75.46 × 56.90 | Script positioning and width differ; excluded. |
| matrix | 122.68 × 73.64 | 129.72 × 76.20 | Different column spacing and width; excluded. |
| integral | 187.48 × 106.03 | 152.33 × 106.74 | Limit placement and width differ; excluded. |
| delimiter | 169.39 × 97.95 | 164.66 × 107.33 | AndroidMath has taller parentheses; excluded. |
| inline-fraction | 62.26 × 53.86 | 51.80 × 53.95 | Different numerator and rule width; excluded. |

## Warmed stages

Six fresh instrumentation processes alternated initial engine order, with 30-second pauses between rounds. Each measured 100 iterations per accepted formula and stage after 30 untimed warmups (600 pooled samples). Cells are p50/p90/p99 microseconds. Parse starts from the same LaTeX string; layout starts from a parsed representation; draw/redraw reuse a bitmap; render combines parse, layout and draw. View update forces a new formula's measurement/layout; view render combines update and draw. Bitmap clearing and allocation are outside timed intervals.

| Formula | Stage | Math Motif | AndroidMath |
| --- | --- | ---: | ---: |
| inline-add | Parse | 29.2/34.8/39.4 | 16.5/24.2/32.5 |
| inline-add | Layout | 374.9/444.7/527.5 | 248.0/268.3/387.7 |
| inline-add | Draw | 34.5/36.8/68.1 | 513.5/589.8/640.3 |
| inline-add | Render | 455.3/576.5/743.2 | 726.3/825.6/976.9 |
| inline-add | View update/measure | 344.7/407.7/486.8 | 184.1/204.6/276.9 |
| inline-add | View redraw | 34.8/36.9/60.6 | 480.0/526.2/593.5 |
| inline-add | View render | 414.4/511.4/589.6 | 717.8/838.5/1194.2 |
| quadratic | Parse | 55.1/60.0/125.9 | 47.2/52.6/91.3 |
| quadratic | Layout | 918.0/1029.0/1161.3 | 656.5/727.9/782.4 |
| quadratic | Draw | 137.6/154.8/190.1 | 1826.3/2063.4/2821.2 |
| quadratic | Render | 1376.3/1883.7/2459.6 | 2726.3/2954.2/3234.4 |
| quadratic | View update/measure | 1007.0/1162.8/1384.0 | 619.8/684.6/770.7 |
| quadratic | View redraw | 136.3/154.1/196.4 | 1822.6/1996.6/4189.2 |
| quadratic | View render | 1301.8/1544.9/1884.8 | 2650.5/3217.5/3607.4 |
| radical | Parse | 28.9/31.9/115.1 | 11.1/17.2/25.5 |
| radical | Layout | 469.1/565.2/920.0 | 308.9/345.6/421.8 |
| radical | Draw | 72.3/79.7/135.7 | 958.2/1055.2/2743.0 |
| radical | Render | 692.3/975.1/1464.9 | 1391.2/1598.5/3434.7 |
| radical | View update/measure | 514.0/591.4/657.6 | 344.8/396.0/446.1 |
| radical | View redraw | 79.1/81.2/128.3 | 962.3/1029.5/1109.9 |
| radical | View render | 670.0/824.9/975.7 | 1422.7/1611.3/1881.9 |

## First view render

Before warming each case, the harness separately measured creation, initial formula assignment and measure/layout, and first draw. Cells below contain medians (milliseconds) across six fresh processes for each stage; the final column for each engine sums the three operations per observation before taking the median. Only the first case includes fresh-process caches for both engines. Font initialization is measured separately because it occurs once per process.

| Formula | Motif create / update / draw / total (ms) | AndroidMath create / update / draw / total (ms) |
| --- | ---: | ---: |
| inline-add | 1.09/26.08/1.41/28.57 | 5.00/7.51/2.43/14.79 |
| quadratic | 0.08/2.11/0.92/3.12 | 0.21/1.68/2.43/4.33 |
| radical | 0.10/1.32/0.58/1.97 | 0.23/0.81/1.41/2.50 |

Median Math Motif font initialization was 8.20 ms.

Median AndroidMath font initialization was 21.39 ms.

The matching-input results concern this physical phone and these three reviewed typesettings. The rendering implementations use different paths (Android Canvas glyph drawing versus AndroidMath's bitmap/path rendering), so rendering speed is host- and workload-dependent. In these samples AndroidMath had faster median parse and layout for each comparable formula, while Math Motif had faster draw and redraw. Median end-to-end latency was 455 versus 726 μs for inline addition, 1,376 versus 2,726 μs for quadratic, and 692 versus 1,391 μs for radical. The differences should be evaluated by stage and formula. The study does not measure GPU composition or frame scheduling, and it does not establish speed across all Android devices or LaTeX expressions.

The [full timing summary](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/androidmath/results-redmi13/summary.tsv) and the [individual round directories](https://github.com/vocaro/math-motif/tree/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/androidmath/results-redmi13) contain every timing observation, instrumentation output, and before/after conditions. The [untimed visual JSON](https://github.com/vocaro/math-motif/blob/b3ba3aa05319519847ce3415ba83a9410c090a32/tools/layoutperformance/androidmath/results-redmi13/visual.json) records layout dimensions for all nine cases. Device serials have been removed from the published evidence; the original local reports remain in the runner's output directory.

To regenerate the summary, take the raw files from the commit that has them:

```sh
records=$(mktemp -d)
git archive b3ba3aa tools/layoutperformance/androidmath/results-redmi13 | tar -x -C "$records"
python3 tools/layoutperformance/androidmath/summarize.py "$records"/tools/layoutperformance/androidmath/results-redmi13/round-*/comparison.json
```

See the [API and regression review](README.md#api-and-regression-review) for additional candidate host integration and update tests.
