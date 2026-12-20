# Choosing math typography

[Latin Modern Math](https://ctan.org/pkg/lm-math) gives formulas the familiar Computer Modern appearance of TeX and is a good choice for an app seeking the lighter, traditional style shown in the [AndroidMath gallery](https://github.com/gregcockroft/AndroidMath/blob/master/img/phonescreen.png). STIX Two Math is a good general-purpose serif choice for readable small scripts. Noto Sans Math provides a coordinated sans-serif alternative. All three can be selected with an ordinary `MathStyle` using the examples below.

## Comparison renderings

The same quadratic formula, nested fraction with scripts, and summation are shown at the same respective sizes within each figure. The quadratic LaTeX input is the [README example](examples/latex/quadratic.latex). The remaining two formulas are in the comparison renderer. All use display mode with black text on white and no imposed maximum width.

![macOS rendering comparison](renderings/font-comparison.png)

macOS 27.2.1 (26B131), with CoreText and CoreGraphics at 2 pixels per point. The system default selects STIX Two Math. Times New Roman illustrates the engine's non-MATH fallback on macOS.

![Android rendering comparison](renderings/android-font-comparison.png)

Android 15 API 35 `default` arm64-v8a emulator with the default platform font and three explicitly supplied files. Android's font sizes are pixels. The figure uses 56 pixels and 36 pixels (the same 2× raster sizes as the macOS figure). The rendering probe draws to a bitmap Canvas. Device fonts, screen display scaling and hardware rasterization can vary.

![Windows quadratic comparison](renderings/windows-font-comparison.png)

Windows DirectWrite and Direct2D from the [release-artifact workflow](https://github.com/vocaro/math-motif/actions/runs/50630816330), x64 and ARM64. Both architectures produced byte-identical PNGs for the five rendering probe formulas. The quadratic here uses the equivalent MathML formula at 56 device-independent pixels and is shown at its recorded scale. The system-font PNG measures 559 × 197 pixels and the explicit STIX image measures 539 × 189 pixels, including 48 pixels of total padding in each dimension. That leaves approximately 491 × 141 pixels for STIX's layout, in close agreement with the 2× macOS metrics. The system font produces slightly larger geometry and a heavier-looking fraction bar in this example. The three-formula, four-font Windows reproduction below also accepts Latin Modern and Noto Sans Math.

| Selected font | Quadratic (macOS, pt) | Nested (macOS, pt) | Sum (macOS, pt) | Fraction and radical rule, em |
| --- | ---: | ---: | ---: | ---: |
| STIX Two Math | 245.40 × 70.18 | 64.61 × 65.93 | 119.49 × 74.57 | 0.068 |
| Latin Modern Math | 255.24 × 70.23 | 67.35 × 52.90 | 131.21 × 72.62 | 0.040 |
| Noto Sans Math | 234.43 × 76.16 | 60.88 × 57.58 | 117.29 × 72.51 | 0.071 |
| Times New Roman | 224.21 × 68.12 | 59.62 × 53.20 | 110.31 × 71.82 | Core fallback |

Dimensions are layout width × (ascent + descent) from the Swift API. Rule thicknesses are unadjusted MATH constants divided by each font's units per em. Font metrics influence script positioning, fraction gaps, radical shapes and large operator sizes, as well as the outlines themselves. Latin Modern's thin rules and wider letter spacing in these formulas give it a lighter appearance. At the smaller size STIX's heavier rules and generous vertical separation make the nested fraction and scripts easier to distinguish in these examples. Noto's relatively even strokes and visibly sans-serif letterforms suit sans-serif UI text. The Android default is compact, with the summation glyph remaining at text size and the radical drawn by the engine. For a device with no installed MATH font, using any of the three dedicated math fonts is a clear way to obtain larger operators and font-specific spacing.

The concrete dimensions depend on the font and backend. For example, even though the STIX geometry agrees closely between the two renderings, glyph rasterization varies. Comparing at fixed point sizes also reveals differences in x-height and stroke weight. Increasing font size modestly is an option if a chosen font's scripts become too small. No custom spacing or radical drawing preset is required to get these visual choices.

## Selecting a font

On Apple platforms, make the chosen font available to CoreText (for an app font, process registration or the host's font registration mechanism suffices). Then set its exact PostScript name:

```swift
let style = MathStyle(fontSize: 28, color: CGColor(gray: 0, alpha: 1),
                      isDisplay: true, fontName: "LatinModernMath-Regular")
```

On Android, put the versioned font file in the app's assets and pass the constructed font to the style. There is no need to install it device-wide:

```kotlin
val latinModern = android.graphics.fonts.Font.Builder(context.assets, "latinmodern-math.otf").build()
val style = MathStyle(fontSize = 56f, isDisplay = true, font = latinModern)
```

Windows can use an installed font by its PostScript name, or load a font file directly:

```cpp
math_motif::Style style;
style.font_size = 28;
style.is_display = true;
style.font_file = "latinmodern-math.otf";
```

```csharp
var style = new MathStyle(28) { IsDisplay = true, FontFile = "latinmodern-math.otf" };
```

See [the font guide](user-guide.md#fonts), [Android fonts](user-guide.md#android-fonts), and [Windows fonts](user-guide.md#windows-fonts) for the supported selection, fallback and variation APIs. Windows examples use the existing APIs. The Windows rendering probe illustrates the DirectWrite and Direct2D output for the system font and STIX at a fixed scale.

## Font sources and app size

| File | Version | Bytes | License and source |
| --- | --- | ---: | --- |
| `STIXTwoMath.otf` | 2.13 b171 | 838,652 | [SIL Open Font License 1.1](https://github.com/stipub/stixfonts) |
| `latinmodern-math.otf` | 1.959 | 733,736 | [GUST Font License](https://ctan.org/pkg/lm-math) |
| `NotoSansMath-Regular.ttf` | 3.000 | 1,015,396 | [SIL Open Font License 1.1](https://github.com/notofonts/math) |

These are the uncompressed font file sizes, independent of CPU architecture. Actual download and installed-app size depend on package compression. An app that redistributes a font should use the upstream font file and include the corresponding upstream license and copyright notices. The fonts are separate from the library and none of these comparison files needs to be bundled into Math Motif itself. The default font on Apple systems and the Android device's own fallback font do not add to an app's bundle size.

## Regenerating the figures

Use the pinned STIX file from [the test font fetcher](../scripts/fetch-test-fonts.sh), the Latin Modern font from [CTAN](https://mirrors.ctan.org/fonts/lm-math.zip), and the Noto file at [this Google Fonts commit](https://github.com/google/fonts/blob/dbd1ab6e65dc59bcda3ca8de9fd372f58f98e0af/ofl/notosansmath/NotoSansMath-Regular.ttf). Place the extracted font files in `src/target/test-fonts` for the Android test app. Verify these SHA-256 digests against the files (in the same filename order as the table):

```text
3a5f3f26f40d5698b3c62dd085d48d6663696a3f80825aab8b553d5097518e8c  STIXTwoMath.otf
6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f  latinmodern-math.otf
3f495fe933c06786e4d5f6d86b8ee70b6753a68ee3b9d87528726de0f6e2c47d  NotoSansMath-Regular.ttf
```

For macOS, build the library as described in [the gallery instructions](developer-guide.md#regenerating-the-readme-gallery), then run:

```sh
gallery_build="$(swift build --show-bin-path)"
swiftc -swift-version 6 -target "$(uname -m)-apple-macosx27.0" -parse-as-library \
  -I "$gallery_build" -L "$gallery_build" -lMathMotif -lmath_motif \
  -I src/bindings/apple/generated/CMathMotif.xcframework/macos-arm64/Headers/CMathMotif \
  doc/examples/CompareMathFonts.swift -o .build/compare-math-fonts
.build/compare-math-fonts src/target/test-fonts/latinmodern-math.otf \
  src/target/test-fonts/NotoSansMath-Regular.ttf doc/renderings/font-comparison.png
```

The renderer registers the two alternative fonts for its own process and prints the measured layout metrics. Use a Mac with the referenced system STIX Two Math installed.

For Android, build the normal native libraries and instrumentation APK using [the developer guide](developer-guide.md#android-builds). Install the debug instrumentation APK on an API 35 emulator (or select a representative device). Then collect four runs, retaining the native pixel size of each PNG:

```sh
adb install -r src/bindings/android/build/outputs/apk/androidTest/debug/math-motif-debug-androidTest.apk
for font in default STIXTwoMath.otf latinmodern-math.otf NotoSansMath-Regular.ttf; do
    case "$font" in
        STIXTwoMath.otf) label=stix ;;
        latinmodern-math.otf) label=latin-modern ;;
        NotoSansMath-Regular.ttf) label=noto ;;
        default) label=default ;;
    esac
    if [ "$font" = default ]; then
        adb shell am instrument -w -e fontComparison true \
          -e class com.vocaro.mathmotif.FontComparisonProbe com.vocaro.mathmotif.test/androidx.test.runner.AndroidJUnitRunner
    else
        adb shell am instrument -w -e fontComparison true -e font "$font" \
          -e class com.vocaro.mathmotif.FontComparisonProbe com.vocaro.mathmotif.test/androidx.test.runner.AndroidJUnitRunner
    fi
    mkdir -p ".build/font-comparison/android/$label"
    adb pull /sdcard/Android/data/com.vocaro.mathmotif.test/files/font-comparison/. ".build/font-comparison/android/$label"
done
python3 doc/examples/CompareAndroidMathFonts.py .build/font-comparison/android doc/renderings/android-font-comparison.png
```

The last command needs Pillow. Its canvas compositor keeps the original pixel dimensions and adds only labels and separators.

For Windows, restore the [native C# gallery](examples/native/README.md#windows) using a local NuGet source containing the matching native package. Put the three hash-verified fonts in a dedicated directory. Run the typography probe from the repository root in Git Bash, setting `version` to the version of the package restored above:

```sh
version=2.0.0
fonts="$PWD/.build/comparison-fonts"
gallery=doc/examples/native/windows-dotnet/Gallery.csproj
output="$PWD/.build/font-comparison/windows"
dotnet run --project "$gallery" --no-restore -c Release -p:MathMotifVersion="$version" \n  -- --font-comparison "$output/default"
dotnet run --project "$gallery" --no-restore -c Release -p:MathMotifVersion="$version" \n  -- --font-comparison "$output/stix" "$fonts/STIXTwoMath.otf"
dotnet run --project "$gallery" --no-restore -c Release -p:MathMotifVersion="$version" \n  -- --font-comparison "$output/latin-modern" "$fonts/latinmodern-math.otf"
dotnet run --project "$gallery" --no-restore -c Release -p:MathMotifVersion="$version" \n  -- --font-comparison "$output/noto" "$fonts/NotoSansMath-Regular.ttf"
```

Each run produces `quadratic.png`, `nested.png`, and `large-operator.png` using the same LaTeX strings and sizes as the Android comparison. The release-artifact workflow publishes these four sets in `windows-typography-windows-latest` and `windows-typography-windows-11-arm`. The existing Python compositor can assemble the Windows files with `--platform Windows` and `--label-font` set to a local Arial font file. Evaluate actual monitor scaling separately from the bitmap comparison.
