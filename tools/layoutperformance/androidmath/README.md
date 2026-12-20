# AndroidMath comparison

This harness compares the Android binding of Math Motif with AndroidMath v1.1.0 using [the shared LaTeX workload](../data/latex-comparison.tsv), the same Latin Modern Math font bytes, 40 device pixels, and the same inline/display mode. Rendering differences and unsupported cases must be reviewed before timing them.

## Build and visual check

The AndroidMath dependency is [v1.1.0 at 170d8e373f3a345727ef1ada2ec34907de1fa1c8](https://github.com/gregcockroft/AndroidMath/tree/170d8e373f3a345727ef1ada2ec34907de1fa1c8). Its JitPack AAR contains all four Android ABIs. The harness verifies the AAR SHA-256 (`2fd80ca27109a7c342a9ee3d4a2f8e973d752d6c91fe5f657b099cd00bae487a`) and checks the embedded Latin Modern Math font SHA-256 (`6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f`) against the pinned source file. No upstream code or font binaries are redistributed here. AndroidMath is MIT-licensed; its bundled Latin Modern and TeX Gyre Termes fonts are under the GUST Font License and XITS under the SIL Open Font License. AndroidMath also embeds FreeType 2 (FreeType License or GPLv2 and compatible third-party components). This harness builds a local test APK, and redistribution requires satisfying the bundled dependency licenses, including the FreeType attribution requirement if choosing its license. [Upstream license](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/LICENSE), [font notices](https://github.com/gregcockroft/AndroidMath/tree/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/main/assets/fonts), [FreeType licensing](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/main/cpp/freetype/LICENSE.TXT).

From the repository root, with the Android build prerequisites from the [developer guide](../../../doc/developer-guide.md#android-builds), build the normal release AAR and fetch the pinned dependency:

```sh
scripts/build-android.sh
gradle -p src/bindings/android assembleRelease
mkdir -p .build/androidmath
curl -fL -o .build/androidmath/AndroidMath-v1.1.0.aar \
  https://jitpack.io/com/github/gregcockroft/AndroidMath/v1.1.0/AndroidMath-v1.1.0.aar
motif_aar="$PWD/src/bindings/android/build/outputs/aar/math-motif-release.aar"
revision=$(git rev-parse HEAD)
```

The main and test APKs use the release build type (signed with the local debug key for installation) with no shrinker or debugger. On the phone, enable USB debugging in Developer options, connect it to the Mac over USB, and approve the computer's debugging key while the phone is unlocked. Run `adb devices -l` and identify its serial. Leave the phone idle and maintain comparable charge, thermal and display conditions during the study.

The physical-device runner selects only the explicitly named serial. It builds and saves the two APKs from the supplied AARs, installs them on that device, performs the untimed visual check, and collects the PNGs, raw report and conditions in a fresh directory. The runner rejects known emulator properties, unauthorized devices and failed instrumentation. If the two APKs have just been built with the identical Gradle properties, pass `--prepared-apks` to reuse them without a redundant build. It leaves other packages alone and updates the local comparison app and test app on the selected device.

```sh
serial=YOUR_DEVICE_SERIAL
python3 tools/layoutperformance/androidmath/run_physical.py \
  --serial "$serial" --directory .build/androidmath/physical visual \
  --motif-aar "$motif_aar" --androidmath-aar "$PWD/.build/androidmath/AndroidMath-v1.1.0.aar" \
  --motif-revision "$revision"
```

Inspect each pair of PNGs (`motif`, `androidMath`, and their `-view` counterparts) and `comparison.json` under `physical/visual`, including matrix delimiters, radical degree, fraction bar and script placement. Record missing or visibly different formulas separately, with an explanation and their measured geometry. Only visually equivalent cases may enter a timing run. Do not declare equivalence based on a successful parse alone. For an emulator visual smoke test, build the APKs with the same Gradle properties (`mathMotifAar`, `androidMathAar`, `mathMotifRevision`) and tasks `assembleRelease assembleReleaseAndroidTest`, then use the APKs and explicit emulator serial with `adb -s SERIAL install -r APK` and `adb -s SERIAL shell am instrument -w com.vocaro.mathcomparison.test/androidx.test.runner.AndroidJUnitRunner`. No emulator timing is supported.

## Physical-device timing

Supply the comma-separated, individually reviewed case IDs. For example, if inline addition and quadratic are accepted:

```sh
python3 tools/layoutperformance/androidmath/run_physical.py \
  --serial "$serial" --directory .build/androidmath/physical timing \
  --accepted inline-add,quadratic
```

This checks the exact APKs saved by the visual phase and reuses already-installed copies when their hashes match. It requires at least six fresh instrumentation rounds, reverses the order every other round, and records 100 or more samples per stage, with a cool-down of at least 30 seconds between rounds. Each round records conditions before and after, its instrumentation log and raw JSON. It rejects missing reports, failures, incomplete samples, and changed device or dependency identities. The complete summary is written to `physical/timing/summary.tsv`. On failure, preserve the partial directory for diagnosis and begin a new visual session in another directory before repeating the study. The phone's model, Android build, density and ABI are in the report. The battery, thermal and refresh-rate snapshots help evaluate comparability, and the operator should also record environmental changes and exclusions.

AndroidMath and Math Motif are linked in one instrumentation process and use identical bitmap-backed Canvas targets. Neither GPU composition nor frame scheduling is measured.

Each stage is measured on the Android main thread after 30 untimed calls. The raw samples are nanoseconds. Parse has no layout or drawing; layout starts from a parsed tree/list; draw has an existing formula and a reset bitmap; end-to-end parses, lays out and draws to the existing bitmap. View update measures assigning a formula and forcing measurement/layout, redraw measures the unchanged view, and view end-to-end measures both update and drawing. Bitmap allocation and clearing are outside the timed intervals. The view layer caches the formula layout in both engines; the Motif host view is the harness's small adapter, whereas AndroidMath has a built-in view. First view creation, update/measure and draw are recorded separately before warm-up on each formula. Font initialization is separately recorded once per instrumentation process. Only the first formula for each engine also captures fresh-process parser/layout initialization. Alternating order and several fresh processes mitigate cache and JIT effects without claiming subsequent rows are process-cold. Use raw files to inspect outliers and the summary's median, p90 and p99 per engine/stage. Report geometry/visual exclusions, device conditions, commands, both dependency revisions and sufficiency of repetitions alongside any comparison of speed.

## Untimed visual smoke

The release APKs ran on the Android API 35 ARM64 emulator (160 dpi) with both engines successfully drawing all nine inputs. Math Motif AAR was built at commit `1a400d3dd129e2125e3a021af6552b4faea0a316` (SHA-256 `d1a63024c8eb00426cf0560a9df9bf132d29d214df96ec461dc5cc7889eaea2f`). No timing samples were taken. The [side-by-side renderings](visual-smoke.png) use the same 40-pixel font scale without rescaling either engine.

The table records direct layout width and total height in device pixels, rounded to two decimal places. Inline addition, quadratic and radical are candidates for further visual review on physical hardware. The other cases showed clear geometry or placement differences and should be excluded from a like-for-like performance aggregate unless the study specifically reports them as different workloads. Review all nine on the physical device before selecting timing cases.

| Case | Math Motif width × height | AndroidMath width × height | Observation |
| --- | ---: | ---: | --- |
| inline-add | 91.78 × 29.96 | 91.78 × 29.96 | Nearly identical geometry and placement. |
| quadratic | 288.41 × 100.32 | 278.52 × 101.84 | Similar formula and bar placement; moderate width difference. |
| nested-fraction | 99.84 × 104.74 | 84.91 × 104.82 | Motif has wider numerator/denominator spacing. |
| radical | 155.17 × 49.60 | 148.02 × 49.60 | Degree and radical bar similar, with different spacing. |
| scripts | 82.60 × 57.72 | 75.46 × 56.90 | Script positioning and width differ. |
| matrix | 122.68 × 73.64 | 129.72 × 76.20 | Cell spacing and overall width differ. |
| integral | 187.48 × 106.03 | 152.33 × 106.74 | Limits are placed differently and Motif is substantially wider. |
| delimiter | 169.39 × 97.95 | 164.66 × 107.33 | AndroidMath uses taller parentheses; height/width differ. |
| inline-fraction | 62.26 × 53.86 | 51.80 × 53.95 | Motif has noticeably wider numerator and bar. |

## API and regression review

The two APIs use the same underlying TeX concepts but offer different host integration surfaces:

```kotlin
// AndroidMath's View owns the parse, layout and draw cycle.
val view = MTMathView(context)
view.fontSize = 40f // Device pixels
view.labelMode = MTMathView.MTMathViewMode.KMTMathViewModeDisplay
view.latex = latex
if (view.lastError.errorcode != MTParseErrors.ErrorNone) showError(view.lastError.errordesc)

// Math Motif exposes the formula and reusable layout for the app's host view.
val node = MathMLNode.parseLatex(latex)
val layout = MathLayout(node, MathStyle(40f, isDisplay = true, font = font), maximumWidth = availableWidth)
layout.draw(canvas, x, baseline)
```

In Java the AndroidMath Kotlin properties have conventional getters/setters (for example `view.setLatex(latex)` and `view.getLastError()`); Math Motif similarly exposes `MathMLNode.parseLatex(latex)` and the `MathLayout` constructor and getters. For Java callers, `MathStyle` and `MathLayout` supply overloaded constructors. Catches of `MathLayoutException` can distinguish invalid markup, unsupported input and bounds exhaustion. AndroidMath's view can show an inline parse error or hide it. Its font size setter copies a font with the requested size, and the `MTFontManager` reads named font assets. Math Motif accepts an Android `Font` and measures in explicit host units. Both have text/display modes. `MTMathView` aligns horizontally and centers vertically, but its `onMeasure` computes natural size rather than folding formulas to a width limit, and it has no baseline override in the pinned source. Math Motif exposes natural/row width, ascent, descent and baseline-relative drawing; the app can wrap within a maximum width and align baselines with surrounding text. [AndroidMath source](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/main/java/com/agog/mathdisplay/MTMathView.kt), [font manager](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/main/java/com/agog/mathdisplay/MTFontManager.kt), [Math Motif Android guide](../../../doc/user-guide.md#android).

AndroidMath's [view instrumentation](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/androidTest/java/com/agog/mathdisplay/ViewInstrumentedTest.kt#L100-L205) checks parse errors and left/center/right views and saves their drawing. Its [font test](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/androidTest/java/com/agog/mathdisplay/FontInstrumentedTest.kt#L36-L90) checks glyph-name mapping, MATH constants, variants and assembly. Its [typesetter tests](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/androidTest/java/com/agog/mathdisplay/TypesetterInstrumentedTest.kt) assert detailed positions for scripts, degrees, delimiters, fractions and operator limits. Its [builder tests](https://github.com/gregcockroft/AndroidMath/blob/170d8e373f3a345727ef1ada2ec34907de1fa1c8/mathdisplaylib/src/test/java/com/agog/mathdisplay/BuilderUnitTest.kt) cover nested LaTeX and parser errors. Math Motif already has font fallback and native drawing assertions, constrained widths and a shared layout corpus, but its Android host examples and tests are a smaller target for repeated changes and screen-density behavior. AndroidMath's suite itself does not establish density, fallback, repeated update or constrained-width guarantees.

Recommended next regression targets are host view alignment/measurement at different densities, a valid-to-invalid-to-valid LaTeX update with resize, and repeat updates between short and tall equations that preserve baseline placement and do not retain the previous layout. Reuse Motif's own tests and sample host when adding those checks. Keep the explicit layout API and add a reusable sample host view with clear error presentation before considering another library-level View API. Do not copy upstream test expressions or code without preserving applicable MIT attribution.

See the [physical Redmi 13 measurement](measurements-redmi13.md) for the recorded comparison, raw samples, and device conditions. Its results describe the three visually reviewed cases on that device.
