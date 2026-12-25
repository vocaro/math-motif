# SwiftMath and Math Motif comparison

See the [recorded macOS measurement and visual comparison](measurements-macos.md), [physical iPad Air (M3) measurements](measurements-ipad-m3.md), and [physical iPhone measurements](measurements-iphones.md).

The [shared formula set](../data/latex-comparison.tsv) contains both inline and display math. The comparison uses SwiftMath revision [`c4e9bd8c5722`](https://github.com/mgriebling/SwiftMath/tree/c4e9bd8c572266dfde749673e0119548ff25face) and the current Math Motif checkout. It uses the public `MTMathUILabel` API and Math Motif's public layout API.

## Run on macOS

From the Math Motif repository root, with the pinned Rust toolchain and Swift 6.2 or later:

```sh
scripts/build-rust-core.sh macos
swift build --package-path tools/layoutperformance/swiftmath/macos -c release --jobs 2
benchmark=$(swift build --package-path tools/layoutperformance/swiftmath/macos -c release --show-bin-path)/Compare
font=tools/layoutperformance/swiftmath/macos/.build/checkouts/SwiftMath/Sources/SwiftMath/mathFonts.bundle/latinmodern-math.otf
fixture=tools/layoutperformance/data/latex-comparison.tsv
mkdir -p .build/swiftmath-comparison
shasum -a 256 "$font"
"$benchmark" "$fixture" "$font" .build/swiftmath-comparison/motif-first motif 200
"$benchmark" "$fixture" "$font" .build/swiftmath-comparison/swiftmath-first swiftmath 200
python3 tools/layoutperformance/swiftmath/summarize.py .build/swiftmath-comparison/*/report.json
```

`--record FILE` also writes the summary as JSON, with every first render. The first formula is cold only once in a process, so launch the program several times in each order, with a new output folder each time, to see how the cold render varies.

Locate the pinned checkout under SwiftPM's `.build/checkouts` directory if the folder name differs on your machine. The font's SHA-256 is `6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f`. Record the machine model, operating-system build, Swift version, Math Motif revision, power state, and other concurrent work with the results. For controlled timings, run both comparison commands together in an exclusive Queuekeeper admission (`qk admit --exclusive --here -- COMMAND`).

Each run records JSON raw nanoseconds and geometry (width, ascent, descent), along with a PNG for each formula and engine. Review the visual output for missing or changed glyphs, incomplete scripts or matrices, and materially different typesetting before using a timing. The PNGs put both formulas at a common baseline on the same transparent bitmap with a 28-point Latin Modern Math font. Repeated draws reuse the bitmap. The first observation per formula precedes its warm-up; only the first formula for each engine is cold with respect to engine process caches. The paired runs reverse engine order, and ten warm-up iterations per engine and formula are excluded.

| Stage | Math Motif | SwiftMath |
| --- | --- | --- |
| First | Parse, layout, draw | Create and configure label, assign LaTeX, layout, draw |
| Parse | `MathMLNode.parse(latex:)` | Assignment to `label.latex`, which parses and also updates view state |
| Layout | Construct `MathLayout` | Lay out the view and construct its display list |
| Draw | Draw the newly built layout | Draw the newly built display list |
| Render | Parse, layout, draw | Update the existing label, layout, draw |
| Redraw | Draw the first immutable layout | Draw the first retained display list |

The SwiftMath label's lower-level typesetter is internal at the pinned revision. The timed redraw uses the label's public display list rather than measuring a window-compositing pass. These times therefore measure formula rasterization into Core Graphics, not full AppKit display updates. Timing differences include the two public APIs' allocation and caching behavior. The command-line harness is for macOS. The [iOS app](#run-on-an-iphone-or-ipad) uses the same measurement code and formula fixture on UIKit. Physical-device measurements must be collected separately before making iPhone or iPad performance claims.

## Run on an iPhone or iPad

With Xcode and [XcodeGen](https://github.com/yonaskolb/XcodeGen) installed, clone the pinned SwiftMath checkout and generate the app project from the repository root:

```sh
mkdir -p .build/swiftmath-device
git clone https://github.com/mgriebling/SwiftMath.git .build/swiftmath-device/SwiftMath
git -C .build/swiftmath-device/SwiftMath checkout c4e9bd8c572266dfde749673e0119548ff25face
scripts/build-rust-core.sh ios ios-simulator
tools/layoutperformance/swiftmath/prepare-ios.sh .build/swiftmath-device/SwiftMath
```

The generator checks the upstream revision, clean checkout and Latin Modern font hash, copies the shared TSV and font into ignored build resources, and records the Math Motif source revision. Use a clean Math Motif checkout for recorded measurements. Open `tools/layoutperformance/swiftmath/SwiftMathDeviceComparison.xcodeproj` in Xcode. Select a development team under Signing & Capabilities for the app target, select the attached physical iPhone or iPad, and run the Release scheme. The device must have Developer Mode enabled and trust the Mac. Alternatively, after signing is configured, build for the attached device and install using `xcrun devicectl device install app`. Keep any local signing configuration or generated project files out of version control.

The simulator can build and check the visual export, but the app rejects timed runs on a simulator. On a physical device use Visual comparison first, then examine the PNGs in the result folder under Files → On My iPhone/iPad → SwiftMathDeviceComparison. Select only visually equivalent formula IDs, and start a timed run. Relaunch the app for each round, alternate which engine runs first, and record battery, thermal state, OS, hardware, and any other work. Use at least two opposed-order runs (200 warmed samples per case per run) and wait for the device to cool down if needed. The app records its device model, OS, power/thermal conditions, exact input revisions and font hash in each JSON report. The first formula per engine is process-cold; later first-call samples run after earlier formulas. The UIKit display list is rasterized into the same Core Graphics bitmap at a common baseline, with no animation or full-screen compositing measured.

For repeatable fresh launches, substitute the actual physical device identifier and the reviewed formula IDs in these commands. Wait until the app reports its output directory before starting the next run.

```sh
bundle=com.vocaro.mathcomparison.ios
xcrun devicectl device process launch --device "$device" --terminate-existing "$bundle" --visual
xcrun devicectl device process launch --device "$device" --terminate-existing "$bundle" --timed --first motif --cases inline-add,quadratic --iterations 200
xcrun devicectl device process launch --device "$device" --terminate-existing "$bundle" --timed --first swiftmath --cases inline-add,quadratic --iterations 200
mkdir -p .build/swiftmath-device/reports
xcrun devicectl device copy from --device "$device" --domain-type appDataContainer --domain-identifier "$bundle" --source Documents --destination .build/swiftmath-device/reports
```

Use `summarize.py` on the two selected timed reports; visual-only reports contain PNGs and geometry without timing samples. Retain the reports separately from the macOS data and exclude visibly different cases from like-for-like comparisons.

## Host API and test review

SwiftMath's [`MTMathUILabel`](https://github.com/mgriebling/SwiftMath/blob/c4e9bd8c572266dfde749673e0119548ff25face/Sources/SwiftMath/MathRender/MTMathUILabel.swift) is a native view with a font, text color, insets, alignment, intrinsic size, line wrapping, and a parse error that an app can display inline. Math Motif separates parsing from reusable drawing, takes an optional layout width (including the first row's available width), and exposes per-row ascents and descents for host text layout.

```swift
// SwiftMath (AppKit)
let label = MTMathUILabel()
label.font = MTFontManager().latinModernFont(withSize: 28)
label.labelMode = .text
label.latex = "x+1"
if let error = label.error { /* present or record error */ }
let measured = label.intrinsicContentSize

// Math Motif (with a Core Graphics drawing context)
let root = try MathMLNode.parse(latex: "x+1")
let style = MathStyle(fontSize: 28, color: CGColor(gray: 0, alpha: 1))
let layout = try MathLayout(root, style: style, maximumWidth: 200)
layout.draw(in: context, baselineOrigin: CGPoint(x: 0, y: layout.descent))
```

SwiftMath's [`MathDelimiterTests`](https://github.com/mgriebling/SwiftMath/blob/c4e9bd8c572266dfde749673e0119548ff25face/Tests/SwiftMathTests/MathDelimiterTests.swift) separate delimiter styles, malformed commands, and mismatched wrappers. [`TeXConventionsTests`](https://github.com/mgriebling/SwiftMath/blob/c4e9bd8c572266dfde749673e0119548ff25face/Tests/SwiftMathTests/TeXConventionsTests.swift) check the effect of explicit display fractions and inline operator limits. [`FractionBarOverlapTests`](https://github.com/mgriebling/SwiftMath/blob/c4e9bd8c572266dfde749673e0119548ff25face/Tests/SwiftMathTests/FractionBarOverlapTests.swift) examine clearance around fraction bars with different nesting. Math Motif's [parser tests](../../../tests/apple/ParserTests.swift), [script and limit tests](../../../tests/apple/ScriptAndLimitTests.swift), and [fraction and radical tests](../../../tests/apple/FractionAndRadicalTests.swift) cover comparable shared-engine invariants. Dedicated end-to-end LaTeX cases for style changes and nested delimiter sizing across the parse-to-draw path would complement the MathML geometry coverage. A native optional label wrapper could be useful to callers who want standalone equations with intrinsic sizing, while keeping the existing layout and baseline API for inline reader integration.

The SwiftMath dependency is [MIT licensed](https://github.com/mgriebling/SwiftMath/blob/c4e9bd8c572266dfde749673e0119548ff25face/LICENSE), with separate licenses for its bundled fonts. Latin Modern Math is under the GUST Font License. This comparison references the upstream package and font in its checkout and distributes no upstream code or font. If adapting upstream test code rather than independently writing cases from behavioral observations, preserve the MIT copyright and license notice.
