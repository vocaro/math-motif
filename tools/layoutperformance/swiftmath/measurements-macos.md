# macOS measurement

The [comparison harness](README.md) was measured against Math Motif commit `b8aaf16891c48b662477020e251733801a3993db` and SwiftMath commit `c4e9bd8c572266dfde749673e0119548ff25face`, on December 19, 2026 local time. The Math Motif core and both Swift packages were built in release configuration. Both used the same pinned Latin Modern Math font at 28 points in a 1024 × 512 Core Graphics bitmap. The font was registered from the upstream checkout and its file matched the CoreText-selected file byte for byte.

Hardware was an Apple M5 Max Mac17,6 with 18 CPU cores and 36 GiB memory, running macOS 27.2.1 (26B131) and Apple Swift 6.4.2. Queuekeeper admitted both runs exclusively, and the Mac was on battery power (39%). Each of two fresh processes reversed the engine order; each measured 200 iterations after ten warm-up iterations per formula and stage. No errors occurred in either run. These are local measurements on this Mac, and no iOS performance measurements have been made.

## Visual review

![Comparison of nine formulas rendered with both engines](comparison.png)

All nine formulas contain the intended visible symbols, rules and delimiters. The first two have closely comparable visible geometry. The other seven differ in styling or placement and are reported separately rather than averaged with the first two.

| Formula | Observation | Math Motif width × height (pt) | SwiftMath width × height (pt) |
| --- | --- | ---: | ---: |
| inline-add | same visible structure and dimensions | 64.2 × 21.0 | 64.2 × 21.0 |
| quadratic | similar visible structure; minor horizontal spacing | 201.9 × 70.2 | 194.6 × 70.5 |
| nested-fraction | nested fraction parts are markedly smaller in Math Motif | 69.9 × 73.3 | 64.2 × 115.0 |
| radical | SwiftMath uses a visibly larger degree | 108.6 × 34.7 | 109.8 × 34.7 |
| scripts | subscript depth and glyph size differ | 57.8 × 40.4 | 52.8 × 39.0 |
| matrix | column spacing differs | 85.9 × 51.5 | 97.0 × 53.3 |
| integral | limit position and horizontal gap differ | 131.2 × 74.2 | 106.6 × 74.7 |
| delimiter | superscript placement differs relative to the closing delimiter | 118.6 × 68.6 | 121.5 × 67.0 |
| inline-fraction | different numerator and denominator sizing | 43.6 × 37.7 | 64.2 × 47.3 |

## Render and redraw

Each warmed cell reports the pooled median and 95th-percentile latency (p50/p95), in microseconds, from 400 observations. The first-render column contains the individual observations in engine-order run sequence, in microseconds. The first `inline-add` render for each engine includes cold font/engine caches. Other first observations have potentially warmed process caches. The first-render values also include setup of a new native label for SwiftMath and therefore have different setup work from Math Motif's first render.

### Comparable visible output

| Formula | Motif render | SwiftMath render | Motif redraw | SwiftMath redraw | Motif first | SwiftMath first |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| inline-add | 18.9/19.9 | 21.6/22.5 | 1.6/1.8 | 1.9/1.9 | 15866.0, 13504.0 | 8330.3, 6260.0 |
| quadratic | 63.7/68.0 | 225.1/240.7 | 6.2/6.4 | 8.9/9.8 | 445.5, 351.9 | 1023.8, 781.9 |

### Visibly different styling or placement

| Formula | Motif render | SwiftMath render | Motif redraw | SwiftMath redraw | Motif first | SwiftMath first |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| nested-fraction | 46.0/47.7 | 94.8/98.7 | 4.1/4.2 | 7.9/8.3 | 210.6, 191.6 | 330.0, 331.8 |
| radical | 34.5/37.2 | 188.4/204.8 | 3.3/3.7 | 6.3/7.0 | 113.1, 106.6 | 349.9, 293.7 |
| scripts | 23.6/24.9 | 74.0/76.4 | 3.0/3.2 | 4.0/4.2 | 120.3, 129.8 | 333.4, 342.3 |
| matrix | 48.5/52.2 | 290.8/314.1 | 3.2/3.5 | 5.2/5.7 | 263.7, 205.4 | 539.1, 525.1 |
| integral | 25.8/26.6 | 105.5/118.9 | 3.7/4.0 | 5.2/5.7 | 156.6, 139.7 | 411.2, 441.5 |
| delimiter | 56.2/61.7 | 313.0/329.6 | 4.6/5.1 | 8.2/8.8 | 182.8, 177.2 | 527.4, 568.3 |
| inline-fraction | 25.5/26.5 | 42.5/44.1 | 2.0/2.1 | 3.6/3.8 | 56.1, 54.6 | 140.8, 187.7 |

## Parse, layout and draw stages

The SwiftMath parse stage includes setting label state, and its layout stage includes native view layout. These are reported as such rather than treating them as pure parser or typesetter calls. Units are p50/p95 microseconds (400 samples each).

| Formula | Motif parse | SwiftMath parse + set label | Motif layout | SwiftMath label layout | Motif draw | SwiftMath draw |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| inline-add | 0.5/0.6 | 1.1/1.2 | 16.2/17.0 | 19.0/19.7 | 1.9/2.0 | 2.2/2.3 |
| quadratic | 2.3/2.5 | 6.3/7.0 | 53.7/57.8 | 211.0/226.2 | 6.7/7.0 | 11.5/12.6 |
| nested-fraction | 1.9/2.0 | 6.0/6.2 | 38.8/40.3 | 82.4/85.2 | 4.6/4.8 | 9.0/9.3 |
| radical | 1.2/1.3 | 3.0/3.3 | 28.8/31.3 | 179.2/194.7 | 3.7/4.1 | 8.5/9.3 |
| scripts | 1.3/1.4 | 2.5/2.6 | 18.3/19.3 | 69.1/71.3 | 3.3/3.5 | 4.7/4.9 |
| matrix | 1.9/2.0 | 5.9/6.8 | 42.2/45.3 | 280.4/302.0 | 3.5/3.8 | 7.2/7.9 |
| integral | 1.5/1.6 | 3.9/4.3 | 19.5/20.1 | 96.9/106.4 | 4.0/4.2 | 7.3/8.0 |
| delimiter | 2.2/2.5 | 5.3/5.8 | 48.0/52.8 | 300.0/316.1 | 5.1/5.5 | 10.7/11.4 |
| inline-fraction | 1.0/1.0 | 2.7/2.8 | 21.9/22.5 | 37.0/38.3 | 2.3/2.4 | 4.2/4.3 |

For the comparable cases, warmed end-to-end rendering is about 19 versus 22 microseconds for inline addition, and 64 versus 225 microseconds for the quadratic fraction. Repeated draw costs are much smaller than building the complex formulas in both libraries. Cold first rendering of the first formula is slower in Math Motif on this run. Verify that result across additional machines and independent process launches before attributing a particular difference to font or engine setup. The visibly different cases establish timing for the requested inputs with each library's chosen presentation, but do not establish speed ratios for equivalent layout work. The sample is small and cannot represent all LaTeX math expressions.

The [API and test review](README.md#host-api-and-test-review) identifies potential follow-up coverage and native integration ideas. Comparing nested fraction style and superscript attachment after a sized delimiter against TeX's intended geometry would be an especially useful targeted check. It is important to repeat the measurements on physical iOS hardware before drawing cross-platform conclusions.
