# User guide

Math Motif takes MathML, presentation or content, or LaTeX math and produces an immutable layout and a spoken description. You can prepare layouts on a background thread and reuse them when redrawing. Your app supplies the drawing surface and exposes the description to assistive technology.

| Task | Start here |
| --- | --- |
| Install a package and draw a formula | [Apple](#apple) · [Android](#android) · [Windows](#windows) |
| Check an input document | [LaTeX input](#latex-input) · [Supported markup](#supported-markup) · [Content MathML](#content-mathml) · [Bounds and limitations](#bounds-and-limitations) |
| Share, reuse and dispose of layouts, and handle errors | [Contracts](#contracts) |
| Fit a formula into a paragraph | [Line breaking](#line-breaking) · [Indentation targets](#indentation-targets) |
| Follow a link or outline a part of a formula | [Element boxes](#element-boxes) |
| Find the markup of what is drawn, or where a parse error is | [Links to the source](#links-to-the-source) |
| Lay out a table | [Table sizing and spans](#table-sizing-and-spans) · [Alignment groups](#table-alignment-groups) |
| Mix writing directions | [Directionality](#directionality) · [Elementary math](#elementary-direction-and-columns) |
| Choose a font or supply an image | [Fonts](#fonts) · [Images](#images) · [Image operators](#image-operators) |
| Provide accessible text | [Spoken readings](#spoken-readings) · [Custom vocabularies](#custom-vocabularies) |
| Ship an app | [Redistribution and notices](licenses/THIRD_PARTY_NOTICES.md#redistributing-mathmotif) |

## Upgrading to Math Motif 2.0

Update dependency URLs to `https://github.com/vocaro/math-motif` and use the corresponding package, module and native library names.

| Previous name | 2.0 name |
| --- | --- |
| Swift product and import `MathMLMotif` | `MathMotif` |
| Android namespace `com.vocaro.mathmlmotif` | `com.vocaro.mathmotif` |
| C# NuGet package and namespace `MathMLMotif` | `MathMotif` |
| C++ header `mathml_motif.hpp`, namespace `mathml_motif` | `math_motif.hpp`, namespace `math_motif` |
| C header `mathml_motif.h`, Windows header `mathml_motif_windows.h` | `math_motif.h`, `math_motif_windows.h` |
| Native libraries `mathml_motif_c`, `mathml_motif_windows`, `mathml_motif` | `math_motif_c`, `math_motif_windows`, `math_motif` |
| Swift binary target `CMathMLMotif` | `CMathMotif` |
| Build options prefixed with `MATHML_MOTIF_` | `MATH_MOTIF_` |

The presentation-tree API `MathMLNode` and native `mml_*` functions support both formats.

## Placing a formula

The drawing origin is the left end of the first row's baseline. Reserve `width` horizontally and `ascent + descent` vertically. The ascent is the distance above the baseline. The descent includes any additional rows. To draw a box starting at (0, 0), choose the baseline according to the direction of the y-axis.

| Binding | Baseline y |
| --- | --- |
| [Swift](#apple) | `layout.descent` |
| [Kotlin](#android) | `layout.ascent` |
| [C++](#drawing-with-c) | `layout.ascent()` |
| [C#](#drawing-with-net) | `layout.Ascent` |

The shared sections use Swift names. The [Windows examples](#windows) show how to draw with Direct2D or render to a pixel buffer.

## Contracts

What each binding promises, and what it asks of the host:

| | Swift | Kotlin | C++ | C# |
| --- | --- | --- | --- | --- |
| Units | Points | Those of the style's font size, usually pixels | Direct2D device-independent pixels | Direct2D device-independent pixels |
| Positive y | Up | Down | Down | Down |
| Text offsets and places in markup count | UTF-16 code units | UTF-16 code units | Bytes of UTF-8 | UTF-16 code units |
| Nodes and styles | Mutable values; copies are independent | Immutable; a node copies its attributes and children | Mutable values; copies are independent | Immutable; a node copies its attributes and children |
| Images | Immutable | Copies the bitmap | Copies the pixels | Copies the pixels |
| Margin around a box to clip to | 2 device pixels | 2 device pixels | 2 device pixels | 2 device pixels |
| Freeing a layout | Automatic | Automatic | With the last copy of the `Layout` | `Dispose`, or else the finalizer |
| Letting go of the fonts kept for reuse | `MathLayout.emptyFontCache()` | `MathLayout.emptyFontCache()` | `Layout::empty_font_cache()` | `MathLayout.EmptyFontCache()` |
| Drawing one row | The row draws itself, also without its layout | The row draws itself, also without its layout | `draw_row` on a layout | The row draws itself until its layout is disposed |
| Errors of parsing and layout | `MathLayoutError` | `MathLayoutException` | `LayoutError` | `MathLayoutException` |
| Errors of drawing | None | None of its own | `std::system_error` when Direct2D fails or the target is no render target, `std::out_of_range` for a row that does not exist | An exception for the `HRESULT` when Direct2D fails, `InvalidCastException` for a target that is no render target, `ArgumentException` for `IntPtr.Zero`, `ObjectDisposedException`, `PlatformNotSupportedException` outside Windows |

In every binding:

- **Text offsets.** `tokenTextOffset` places a `malignmark` in the text of its parent. An offset past the end means the end, and one inside a surrogate pair or a UTF-8 sequence means the start of that character.
- **Threads.** A layout does not change after it is made. Any thread may make one, and several may draw the same one at once, each into its own context, canvas or render target. Do not change a C++ node or style on one thread while another reads it.
- **Fonts kept for reuse.** A process keeps the 16 math fonts that its layouts used last, and the fonts they fell back to, so that the next layout does not read them again. One more takes the place of the math font not used for the longest. The same font with the same variation settings is kept once: their order does not matter, and settings that are not finite numbers have no effect. The call in the table lets go of all of them. A layout that exists keeps the fonts it needs, and what no layout uses is released: at once in Swift, C++ and C#, and after the next garbage collection in Kotlin. The next layout finds and reads its font again. Any thread may make the call, also while others lay out.
- **Callbacks.** An image provider is called on the thread that lays out, at most once for each distinct `src`, before layout begins. A [vocabulary](#custom-vocabularies) is called before the reading returns, though not always on the thread that reads: [where a vocabulary runs](#where-a-vocabulary-runs) has the thread and the stack for each binding. Both may be called by several threads at once when the host lays out or reads on several.
- **Errors.** There are six, and [binding parity](binding-parity.md#errors) names each in every language. Three are about the markup. *Unsupported* names an element or a LaTeX command that the core does not know: show the formula's `alttext`. *Limit exceeded* is a formula past one of the [bounds](#bounds), which it names. *Invalid markup* is input that does not parse, or an element with the wrong number of children, and its detail says what is wrong. Three are not about the markup, and the same formula may be laid out once their cause is gone, so log them as faults of the app or of its installation and do not blame the author. *Font unavailable* is a font that cannot be read, or none to lay out with: a font file that is missing from the installation, for example. *Internal error* is a defect in the library, after which the library can still be used. *Parser unavailable* names the input, `MathML` or `LaTeX`, whose parser the build leaves out. A reading of a formula past a bound is not an error: it leaves out the rest, and [says so](#incomplete-readings). What comes of an exception from a host's vocabulary is under [where a vocabulary runs](#where-a-vocabulary-runs).
- **Limits.** The [bounds](#bounds) are the same. A style's font size is kept within 1 through 1,000.

## Apple

The Swift package requires Swift 6.2 or later. It supports iOS and iPadOS 17 or later and macOS 14 or later. Add the dependency to `Package.swift` and the product to the target that draws formulas.

```swift
// In the package's dependencies array
.package(url: "https://github.com/vocaro/math-motif.git", from: "2.0.1")

// In the target's dependencies array
.product(name: "MathMotif", package: "math-motif")
```

SwiftPM downloads the compiled core. It has arm64 slices only: for macOS, for iOS and iPadOS devices, and for the iOS simulator. The package links for Apple silicon Macs, for devices, and for the simulator on an Apple silicon Mac. It does not link for Intel Macs or for any x86_64 build, so an app that builds for both Mac architectures must leave x86_64 out (`ARCHS=arm64`).

For a local checkout, follow the [Apple build instructions](developer-guide.md#apple-builds).

```swift
import CoreGraphics
import Foundation
import MathMotif

// `context` is the CGContext supplied by your drawing code.
let markup = #"<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"#
let formula = try MathMLNode.parse(xml: Data(markup.utf8))
let layout = try MathLayout(formula, style: MathStyle(
    fontSize: 28, color: CGColor(gray: 0, alpha: 1), isDisplay: true))
layout.draw(in: context, baselineOrigin: CGPoint(x: 0, y: layout.descent))
```

In a Core Graphics context with y increasing upward, `layout.descent` places the bottom of the formula at y = 0. If your view uses a downward y-axis, flip the drawing context first. [Drawing.swift](examples/Drawing.swift) also prints the English reading.

Build a `MathMLNode` from your own DOM or use `MathMLNode.parse(xml:)`. If layout throws `MathLayoutError.unsupported(element)`, show the author's `alttext` when available. For spoken feedback, see [Spoken readings](#spoken-readings).

The [native Apple gallery](examples/native/README.md#ios-ipados-and-macos-swiftui) is a shared SwiftUI sample app with responsive drawing and selectable spoken descriptions.

## Android

The Kotlin library [`com.vocaro.mathmotif`](../src/bindings/android) draws directly into an `android.graphics.Canvas`. It shares parsing, layout and speech with the Swift package.

It needs Android 12 (API level 31): the first version that draws glyphs by their numbers (`Canvas.drawGlyphs`) and says which font it falls back to for a character (`TextRunShaper`).

### Android installation

For versions listed in [Maven Central](https://central.sonatype.com/artifact/com.vocaro/math-motif), include `mavenCentral()` and `google()` in your dependency repositories and add the published version to the Android module's Gradle dependencies:

```kotlin
dependencies {
    implementation("com.vocaro:math-motif:VERSION")
}
```

You can also download the Android ZIP from a [GitHub release](https://github.com/vocaro/math-motif/releases) that includes Android artifacts, extract `math-motif.aar` into the app's `libs/` directory, and use the local archive:

```kotlin
dependencies {
    implementation(files("libs/math-motif.aar"))
}
```

Both packages contain the Kotlin library and the native core for the ABIs `arm64-v8a`, `armeabi-v7a` and `x86_64`. A device or emulator that runs only 32-bit `x86` cannot load it. An app that R8 minifies needs no rules of its own for the package, which brings them. For an older release or a development build, [build from a checkout](developer-guide.md#android-builds).

### Drawing on a Canvas

```kotlin
import java.util.Locale
import com.vocaro.mathmotif.MathLayout
import com.vocaro.mathmotif.MathMLNode
import com.vocaro.mathmotif.MathStyle

val markup = """<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"""
val formula = MathMLNode.parse(markup.toByteArray())
val layout = MathLayout(formula, MathStyle(fontSize = 56f, isDisplay = true))
// The left end of the first row's baseline goes to (x, y).
layout.draw(canvas, 0f, layout.ascent)
val reading = formula.accessibilityDescription(Locale.getDefault())
```

[Contracts](#contracts) has the units, y direction, thread use, lifetimes and errors.

- Convert a size in `sp` to the canvas's units before it goes into a `MathStyle`. Everything a layout reports is in the units of the font size.
- A row's `originY` is positive below the first row's baseline.
- `copy(tokenTextOffset = null)` explicitly clears a node's offset.
- Line breaking, rows, element boxes, images and the bounds on untrusted input are those of the Swift package: see [line breaking](#line-breaking), [element boxes](#element-boxes), [images](#images) and [limits](#bounds-and-limitations).

The [native Android gallery](examples/native/README.md#android) is a runnable Activity that draws into a hardware-accelerated Canvas, adapts to its view width, and provides a selectable spoken description.

### Android fonts

The default is an installed math font, such as Noto Sans Math, when the device provides one. A device without a font with a MATH table uses the system's serif. The core then uses built-in constants and draws radicals, fences and stretched arrows itself, and operators such as ∑ and ∫ stay at their text size. The mathematical alphabets come from the system's symbol fonts.

For a math font's typography, give the style one. For releases listed in Maven Central, the optional `com.vocaro:math-motif-font-stix` AAR provides the unmodified STIX Two Math Regular font under the SIL Open Font License, with its original copyright notice, license and changelog. Add it at the same version as `math-motif`:

```kotlin
dependencies {
    implementation("com.vocaro:math-motif-font-stix:VERSION")
}
```

This adds approximately 840 KB of font data before application compression. Any font with a MATH table will do. To use the companion's font:

```kotlin
// Once, and kept: each new Font is read again.
val stix = android.graphics.fonts.Font.Builder(context.assets, "math-motif-font-stix/STIXTwoMath-Regular.otf").build()
val style = MathStyle(fontSize = 56f, font = stix)
```

A font's variation settings are those it was built with (`Font.Builder.setFontVariationSettings`). If a font was built from a caller-provided byte buffer or file, leave that font data unchanged while using it. Characters the math font lacks take the font Android itself falls back to for them. The rest of [the font guide](#fonts), on the MATH table's adjustments and `mathDeviceScale`, applies as written.

A font that markup names is found by [the rule for every platform](#how-a-named-font-is-found), among the fonts that `SystemFonts.getAvailableFonts` lists. Android lists a variable font such as Roboto once, so its bold and italic are also taken from the font's axes.

### Android images

A `MathImageProvider` answers an `mglyph`'s `src` with a `MathImage`: an `android.graphics.Bitmap` with the size and the metrics that [the image guide](#images) describes. A bitmap that is only alpha (`Bitmap.Config.ALPHA_8`) is a mask, filled with its token's color. Layout asks for each distinct `src` once, on the layout thread, before it lays out. The image snapshots the bitmap when constructed. You can modify or recycle the original afterward; `MathImage.bitmap` returns an independent copy. If several threads use the same provider for layout, make the provider safe for concurrent calls.

### Android readings

`accessibilityDescription` reads in English, and `accessibilityDescription(locale)` in the vocabulary for a `java.util.Locale`, as [the speech guide](#spoken-readings) describes. `MathReading.language` is the vocabulary that was used, for a host to choose a voice by.

A host's own vocabulary implements `MathVocabulary` and goes into a `MathVocabularyCatalog`, under the [extension contract](#custom-vocabularies). Where the Swift protocol has a property for each word and a function for each phrase, the Kotlin interface has the core's own shape: `words`, a map from `MathWord`, and one `compose` that is given a `MathPhrase` with its parts. A `MathRegionalVocabulary` inherits a complete existing or built-in vocabulary and forwards any composition that it does not override.

An exception that `compose` throws ends the reading, and `accessibilityDescription` throws it to its caller, with the stack trace of where it was thrown. In the same way, an exception from a `MathImageProvider` reaches the caller of `MathLayout`.

### Android native memory

`MathVocabularyCatalog` is the one class of the package that an app can close. A catalog with an app's vocabularies owns memory outside the Java heap. `close()` frees it at once, or when the readings that are using the catalog return, and a reading that begins later with that catalog throws an `IllegalStateException`. Closing is optional: a catalog that nothing refers to any more is freed soon after the garbage collector finds it, by a daemon thread of the package's named `MathMotif release`. A vocabulary may refer to its own catalog, and both are still collected. An app normally makes one catalog, keeps it and never closes it.

```kotlin
MathVocabularyCatalog(listOf(regional)).use { catalog ->
    val reading = node.accessibilityDescription(Locale.forLanguageTag("en-AU"), catalog)
}
```

Nodes, styles, layouts, rows and images own no native memory, and have nothing to close. The package [keeps fonts for reuse](#contracts) until `MathLayout.emptyFontCache()`: the 16 math fonts used last, and the system's fonts they fell back to. A leak detector may report the `Font` objects and font buffers of those as held by native code. Reuse one `Font` for each math font, rather than building a new one for each layout.

## Windows

On Windows 10 or later, C++ and C# apps load `math_motif_windows.dll`. DirectWrite selects fonts and Direct2D draws the formula. Both bindings use device-independent pixels and measure y downward from the first row's baseline.

| Package | Where | What it is |
| --- | --- | --- |
| C++ | [`src/bindings/windows/cpp`](https://github.com/vocaro/math-motif/tree/main/src/bindings/windows/cpp) | One header, `math_motif.hpp`, for C++17: namespace `math_motif` |
| C# | [`src/bindings/windows/dotnet`](https://github.com/vocaro/math-motif/tree/main/src/bindings/windows/dotnet) | A class library for .NET 10: namespace `MathMotif` |

### Windows installation

Select the Windows x64 or ARM64 SDK ZIP from a [GitHub release](https://github.com/vocaro/math-motif/releases) that includes Windows artifacts. Extract it into a directory that matches the application's target architecture.

#### C++ with CMake

Use CMake 3.16 or later and a Windows compiler targeting the MSVC ABI. A project with `main.cpp` can discover the SDK and copy its native DLL beside the executable:

```cmake
cmake_minimum_required(VERSION 3.16)
project(example CXX)

find_package(MathMotif CONFIG REQUIRED)
add_executable(example main.cpp)
target_link_libraries(example PRIVATE MathMotif::MathMotif)
add_custom_command(TARGET example POST_BUILD
  COMMAND ${CMAKE_COMMAND} -E copy_if_different
    $<TARGET_FILE:MathMotif::MathMotif> $<TARGET_FILE_DIR:example>
  VERBATIM)
```

Configure with the extracted SDK directory on CMake's package search path. With a Visual Studio generator, use `-A x64` for the x64 archive or `-A ARM64` for the ARM64 archive:

```sh
cmake -S . -B build -A x64 -DCMAKE_PREFIX_PATH=C:/sdk/math-motif-win-x64
cmake --build build --config Release
```

The imported target supplies the C++17 requirement, header path, import library, and the DLL location for both Debug and Release consumers. When distributing your application, include the DLL and the SDK's notices. You can also link directly by adding the archive's `include/` directory to the compiler's include path, linking `lib/math_motif_windows.dll.lib`, and putting `bin/math_motif_windows.dll` beside the executable.

#### C# with NuGet

The package ID is `MathMotif`. To install a version published to [NuGet.org](https://www.nuget.org/packages/MathMotif), use the project's configured NuGet sources, which normally include NuGet.org:

```sh
dotnet add package MathMotif --version VERSION
```

For a version available only as a [GitHub release](https://github.com/vocaro/math-motif/releases), download its `MathMotif` `.nupkg` into a local package directory and add it from there:

```sh
dotnet add package MathMotif --version VERSION --source /path/to/packages
```

The package targets `net10.0` (.NET 10) and carries native Windows x64 and ARM64 DLLs selected for the application's runtime. The application must target a compatible .NET framework and use a supported Windows version for that runtime. For older releases and development builds, [build from a checkout](developer-guide.md#windows-builds).

### Drawing with C++

```cpp
#include <d2d1.h>
#include "math_motif.hpp"

namespace mm = math_motif;

mm::Node formula = mm::Node::parse(R"(<math display="block"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>)");
mm::Style style;
style.font_size = 28;
style.is_display = true;
mm::Layout layout(formula, style);

// Between the render target's BeginDraw and EndDraw: the first row's baseline starts at (x, y).
layout.draw(render_target, 0, layout.ascent());

mm::Reading reading = mm::read(formula, "en-GB");
```

[Contracts](#contracts) has the units, y direction, thread use, lifetimes and errors.

- Text is UTF-8 in `std::string`. `token_text_offset.reset()` clears a node's offset.
- `math_motif.hpp` includes nothing of Windows and defines no macro, so a program that draws includes `<d2d1.h>` itself. The two headers may stand in either order, with or without `NOMINMAX`.
- A `Layout` is cheap to copy. A reference from `rows()` is valid for the lifetime of that layout; a copied row keeps its metrics.
- `and`, `or`, `not` and `union` are words of C++, so those of a vocabulary are `Word::logical_and`, `logical_or`, `logical_not` and `set_union`.

The SDK archive contains all required headers. From a checkout, add `src/capi/include` and `src/bindings/windows/native/include` to the include path and link `math_motif_windows.dll.lib`.

### Drawing with .NET

```csharp
using System;
using System.Globalization;
using MathMotif;

MathMLNode formula = MathMLNode.Parse("<math display=\"block\"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>"u8);
using var layout = new MathLayout(formula, new MathStyle(28) { IsDisplay = true });

// Into an ID2D1RenderTarget, between its BeginDraw and EndDraw.
layout.Draw(renderTarget, 0, layout.Ascent);

// Or into pixels, for a host that has no render target: WPF, Windows Forms, a file.
const float scale = 2;
int width = (int)Math.Ceiling(layout.Width * scale);
int height = (int)Math.Ceiling((layout.Ascent + layout.Descent) * scale);
byte[] pixels = layout.Render(width, height, 0, layout.Ascent, scale, MathColor.White);

MathReading reading = formula.GetAccessibilityDescription(CultureInfo.CurrentUICulture);
```

[Contracts](#contracts) has the units, y direction, thread use, lifetimes and errors.

- A node's `Copy()` keeps fields whose replacements are `null`; `WithTokenTextOffset(null)` explicitly clears an offset.
- Dispose a `MathLayout` after use. Its rows and metrics remain readable; drawing or rendering then throws `ObjectDisposedException`. A draw in progress on another thread completes.
- `Draw` takes a pointer to an `ID2D1RenderTarget`, or to another COM interface of the same object, such as its `IUnknown`. The pointer must be to a COM object: any other address cannot be told from one.
- `Render` gives rows from the top of four bytes a pixel: blue, green, red and alpha, with the colors multiplied by the alpha.

The [native Windows galleries](examples/native/README.md#windows) are runnable C++ and C# desktop apps with the same formulas, selectable spoken readings and per-monitor DPI scaling.

### Windows fonts

A style names an installed font by its PostScript name (`font_name`, `FontName`), with variation settings as [the font guide](#fonts) describes (the C# style snapshots its variation dictionary when set and compares its values), or a font file that need not be installed (`font_file`, `FontFile`). Without either, the math font is the first installed of STIX Two Math, Latin Modern Math and Cambria Math, which Windows comes with. Characters it lacks take the font that DirectWrite falls back to for them.

A font file is read into memory and closed, so the app can replace or delete it at any time. The library [keeps the font for reuse](#contracts), once for the process also when it has both C++ and C# code, and does not look at the file again. After a file has changed, or a font was installed, call `Layout::empty_font_cache()` or `MathLayout.EmptyFontCache()`: the next layout reads the file anew, and a layout made before keeps the font it has. On versions of Windows 10 before 1703 the file stays open while its font is in use, so empty the cache and release the layouts that use the font before you replace the file.

### Windows images

An image for an `mglyph` is pixels: blue, green, red and alpha, with the colors multiplied by the alpha, or one byte of alpha for a mask that is filled with its token's color. Its size and metrics are those [the image guide](#images) describes. C++ `Image` and C# `MathImage` snapshot the supplied pixels during construction, and layouts retain the snapshots for repeated drawing. C# `Pixels` returns an independent copy. Providers can be reused and are called on the layout thread, so synchronize any shared mutable provider state when using concurrent layouts.

### Windows readings

Readings are the core's, as [the speech guide](#spoken-readings) describes, in the vocabulary for a BCP 47 tag or a `CultureInfo`. A host's vocabulary has the core's own shape, as on [Android](#android-readings): its words by `Word`, and one `compose` for every `Phrase`.

An exception that `compose` throws ends the reading, and `read` or `GetAccessibilityDescription` throws it to its caller. In the same way, an exception from an `ImageProvider` or a `MathImageProvider` reaches the caller of the `Layout` or `MathLayout` constructor.

See [Placing a formula](#placing-a-formula) for the shared layout rules and [redistribution instructions](licenses/THIRD_PARTY_NOTICES.md#redistributing-mathmotif) for the notices to include with your app.

## LaTeX input

Pass a LaTeX math string to the format-specific parser. For example, the following expressions produce the same fraction tree as the MathML examples above.

| Binding | LaTeX parser |
| --- | --- |
| Swift | `try MathMLNode.parse(latex: #"\frac{a}{b^2}"#)` |
| Kotlin | `MathMLNode.parseLatex("""\frac{a}{b^2}""")` |
| C++ | `Node::parse_latex(R"(\frac{a}{b^2})")` |
| C# | `MathMLNode.ParseLatex(@"\frac{a}{b^2}")` |

Use the resulting node with the existing layout and accessibility APIs. Set display style through the layout style as with MathML. The parser accepts math expressions without surrounding dollar signs or a LaTeX document preamble. It supports fractions, radicals, scripts, matrices, scalable delimiters, single and multiple integrals, math alphabets such as `\mathbf` and `\mathbb`, equation labels with `\tag`, and many named mathematical symbols. The [developer guide](developer-guide.md#input-formats) lists the precise syntax and parsing bounds.

`\dots` draws its three dots at the height that mathematics is normally set with:

- **Centered** beside an operator, where the dots stand for its operands: `a_1+\dots+a_n`, `a<\dots<b`, `\int\dots\int`. An operator on one side is enough, so a series that goes on has centered dots at its end, as in `1+\frac12+\frac14+\dots` and `(1+2+\dots)`.
- **Centered** also between factors in parentheses or square brackets, `(1-x)(1-x^2)\dots(1-x^n)` and `n(n-1)\dots 1`. Authorities differ on dots in products, and beside parentheses the centered ones look better. A closing parenthesis before the dots or an opening one after them is enough.
- **On the baseline** in a list, `x_1,\dots,x_n`, between other factors with no sign between them, `a_1a_2\dots a_n`, and where there is no operator, `f(\dots)`. Dots after a comma stay on the baseline before a relation too: `x_1,x_2,\dots\in S`.

After a relation or a closing parenthesis, a comma decides by what follows it: `a=b=\dots,` ends a formula and has centered dots, and `n=\dots,-1,0,1` is a list and has them on the baseline. Spaces, braces and colors beside the dots make no difference. Use `\cdots` for dots that are always centered, as some publishers have them between factors, and `\ldots` for dots that are always on the baseline.

The `amsmath` package of LaTeX goes by the token after the dots alone. It differs mainly at the end of a formula or group, where it always puts them on the baseline, after a comma, where it centers them before a relation, and beside parentheses, where it puts them on the baseline.

`\mathblank{id}{width}{height}{depth}` makes a [blank](#blanks), room that the app fills in itself. It is an extension: LaTeX has no such command. The `id` is any text without white space and without the characters that are special in LaTeX, and `_` is allowed. Each length is a number that is not negative with the unit `em`, `ex`, `pt`, `pc`, `in`, `cm` or `mm`.

Both parsers are included by default. When building your own library, set `MATH_MOTIF_INPUT_FORMATS=mathml` or `latex` to include a single format. A request for an omitted parser or an unknown LaTeX command produces the existing unsupported error. Malformed math produces an invalid markup error, and expressions past the parsing bounds produce a limit exceeded error.

## Supported markup

[Supported presentation elements and attributes](supported-attributes.md) lists, element by element, what of MathML 3 chapter 3 is drawn as the specification expects.

- **Tokens:** `mi`, `mn`, `mo`, `mtext`, `ms`, `mspace`, `mglyph`.
- **Grouping:** `math`, `mrow`, `mstyle`, `mpadded`, `mphantom`, `semantics`, `maction`, `merror`.
- **Scripts and limits:** `msup`, `msub`, `msubsup`, `mmultiscripts` (with `mprescripts`/`none`), `mover`, `munder`, `munderover` (with [`align`](#underscript-and-overscript-alignment)). `msub`, `msup`, `msubsup` and `mmultiscripts` honor [`subscriptshift` and `superscriptshift`](#script-shifts).
- **Fractions and roots:** `mfrac` (including `linethickness` and `bevelled`), `msqrt`, `mroot`. A root's index goes [in the gap over the sign's tail](#root-indices).
- **Fences and enclosures:** `mfenced`, `menclose`. The `notation` values are `longdiv` (the default), `actuarial`, `radical`, `box`, `roundedbox`, `circle`, `left`, `right`, `top`, `bottom`, `updiagonalstrike`, `downdiagonalstrike`, `verticalstrike`, `horizontalstrike`, `madruwb`, `updiagonalarrow`, `northeastarrow` and `phasorangle`. `northeastarrow` draws the same arrow as `updiagonalarrow`, once when both are given. `phasorangle` draws a line under the content and a slanted side before it. `top` alone draws the bar that `mover` draws with `¯`, and `bottom` alone the one that `munder` draws with `_`, with the same [distance and length](#accents-and-braces) and no padding. An operator inside is not one of the row outside, as in any `menclose`, so that row gives it no operator spacing or limits. MathML 3 asks for a line on that side of the contents. A line as heavy and as far away as a frame's would run into the one over the next letter and move the letters apart, where a bar shows what it covers. With other notations `top` and `bottom` are sides of a frame. The frame is closed at a corner where an upright side of the same element meets the line. At an end where none does, the line stops 0.04 em short, so that the lines of neighboring elements stay apart. For one frame around several elements, put them in one `menclose`. Strikes are 0.046 em thick, or as thick as the font's own lines where those are thinner. A diagonal strike passes its content at both ends: above and below one character, and along its slope for wider content. The box grows above and below to hold it but not at the sides. In a frame or along an arrow it ends at the corners, as it does on wider content that has scripts. To cancel a whole power, put the exponent inside the `menclose`. Other values draw nothing.
- **Errors:** `merror` draws its content in a red frame, with 0.15 em between the frame's line and the content on every side, and on each row where the content wraps. [MathML Core](https://www.w3.org/TR/mathml-core/#error-message-merror) gives the element a border and a light yellow background, and no padding. Without padding the line touches the content: a box is as high as its ink, so the digits of a fraction and the bar of a root would run into it. There is no background unless `mathbackground` asks for one.
- **Tables:** `mtable`, `mtr`, `mtd`, `mlabeledtr`, with `rowalign` (`top`, `bottom`, `center`, `baseline`, `axis`) and `columnalign`. A table's `rowalign` list applies by row, repeating its last value; a row's single value overrides it and a cell's overrides the row. An enclosing `mstyle` or `math` can set the table's default `rowalign` list; an explicit table value overrides that default. Nested style changes apply within their own scope. Labels inherit their row's vertical alignment and accept their own cell override. Labels of different widths beside a table align on the left, or as `columnalign` on the label or its row says. Alignment uses each cell's final size after wrapping; `axis` accounts for the cell's font size. Unspecified vertical alignment remains `baseline` ([MathML 3 §3.5](https://www.w3.org/TR/MathML3/chapter3.html#presm.mtable)). LTR and RTL `maligngroup`/`malignmark` support `groupalign` and `alignmentscope` ([alignment groups](#table-alignment-groups)).
- **Elementary math** (MathML 3 §3.6): `mstack`, `mlongdiv`, `msgroup`, `msrow`, `mscarries`, `mscarry`, `msline`: digit columns with `stackalign`, `charalign`, `charspacing`, `position` and `shift`; lines with their length, overhangs and thickness; carries with `location`, `crossout` and [`scriptsizemultiplier`](#script-sizes); and all ten `longdivstyle` values. The row number in `align` counts rows of digits and each `msline`. It does not count `mscarries`, which annotate the row after them, or the bar that `mlongdiv` draws. The specification does not say whether an `msline` is a row; W3C's test suite counts it.

`mo` follows an operator dictionary for form, spacing, stretchiness, large operators and fences. Stretchy operators use the font's MATH variants and assemblies. Attributes include `displaystyle`, `scriptlevel`, `mathvariant`, `mathsize`, `mathcolor`, `columnalign` and table spacing. A `style` attribute is read for [a few CSS properties](#css-in-a-style-attribute). Inherited `dir` controls token shaping and structural progression, with local overrides; see [the RTL policy for each schema](#directionality).

A `math` without `display` takes the deprecated `mode="display"` as `display="block"` ([MathML 3 §2.2.2](https://www.w3.org/TR/MathML3/chapter2.html#interf.toplevel)). A token without `mathbackground` takes its deprecated `background` instead ([§3.2.2.1](https://www.w3.org/TR/MathML3/chapter3.html#presm.deprecatt)). `fontfamily`, also deprecated there, [names the font of the text](#fonts-named-in-markup). Use `mathvariant` in new formulas: MathML Core does not have `fontfamily`, and the fonts of a device decide what it draws.

`maction` draws and reads the child that `selection` names, or its first. With `actiontype` `tooltip` or `statusline` that is always the first child: the other is the message, which Math Motif neither draws nor reads ([MathML 3 §3.7.1](https://www.w3.org/TR/MathML3/chapter3.html#presm.maction)).

`semantics` draws and reads its first child that is no annotation. Where that is Content MathML, its first `annotation-xml` with the `encoding` `MathML-Presentation` or `application/mathml-presentation+xml` stands in for it, as [MathML 3 §5.1.3](https://www.w3.org/TR/MathML3/chapter5.html#mixing.semantic.annotations) allows. Without one, the [Content MathML](#content-mathml) itself is drawn.

The parser ignores attributes of other namespaces, such as `my:color`, as [MathML 3 §2.1.6](https://www.w3.org/TR/MathML3/chapter2.html#fund.globatt) says. It keeps those of the `xml`, MathML and XLink namespaces under their local names: `xml:id` is read as `id` and `xlink:href` as `href`.

White space in a token collapses to single spaces. `mi`, `mn` and `mo` drop it at the edges; `mtext` and `ms` keep one space there, as browsers do, so that `<mtext>if </mtext>` stays apart from what follows.

`ms` is drawn between its `lquote` and `rquote`, double quotes unless they are given, with a backslash before each of them in its content: `<ms>a"b</ms>` is drawn as `"a\"b"` ([MathML 3 §3.2.8](https://www.w3.org/TR/MathML3/chapter3.html#presm.ms)). Nothing else in it is escaped, a backslash included. Readings say the content alone.

### Italic digits

`mathvariant` draws a letter with the mathematical character that Unicode has for the style, as [MathML Core](https://www.w3.org/TR/mathml-core/#new-text-transform-values) maps it. Unicode has no italic digits, and Core leaves them upright. Math Motif slants them, since an author who writes `mathvariant="italic"`, or the deprecated `fontstyle="italic"`, on a number asks for a number that looks different. The rule, for `italic`, `bold-italic`, `sans-serif-italic` and `sans-serif-bold-italic`:

- A character with a form in the style is drawn with it.
- A digit without one is drawn slanted: the font's own digit for `italic`, its bold digit for `bold-italic`, and its sans-serif or bold sans-serif digit for the other two. A digamma (ϝ) is treated in the same way.
- Any other character takes the italic form it has, with less weight or with serifs: a bold-italic `ı` is `𝚤`, and a sans-serif-italic `α` is `𝛼`.
- A letter of the Latin, Greek or Cyrillic alphabet with no italic form at all, such as `é` or `ж`, is drawn slanted.
- Everything else, such as operators, punctuation and the letters of other alphabets, stays as it is: the decimal point of an italic number is the usual one.

The digits lean as far as the italic `I` of the same style in the math font, so that they match the letters beside them: about 12° in STIX Two Math and 14° in Latin Modern Math. A slanted digit or letter at the end of a token has an italic correction, as the font's italic letters have, which keeps what follows clear of it and tucks a subscript in under it.

Only a style that is asked for slants. A single letter in an `mi` is italic without one, and `<mi>é</mi>` stays upright. In LaTeX, `\mathit{12}` and `\textit{12}` have slanted digits, and `\boldsymbol{12}` has bold upright ones.

### Content MathML

[Content MathML](https://www.w3.org/TR/MathML3/chapter4.html) says what a formula means, and not how it looks. Math Motif converts it to Presentation MathML before layout, so line breaking, element boxes and readings work with it as with any other markup. Both forms are read: MathML 3's pragmatic markup, with elements such as `plus`, and Strict Content MathML, with `csymbol`s of the content dictionaries, named by `cd` or by a `definitionURL` that ends in `cd/arith1#plus`. The same formula is drawn the same in both. A `ci` in a `semantics` whose `annotation-xml` of the encoding `MathML-Content` holds an operator, such as `<tendsto type="above"/>`, applies that operator: strict markup has no other way to name one that is in no content dictionary.

Content MathML can hold Presentation MathML and be held by it: `<mfrac>` can have an `apply` for its numerator, and a `ci` can hold an `msub`.

| Group | Elements |
| --- | --- |
| Tokens | `ci`; `cn` of the types `integer`, `real`, `double`, `hexdouble`, `e-notation`, `rational`, `complex-cartesian`, `complex-polar` and `constant`, with `base`; `csymbol`; `cs` |
| Structure | `apply`, `bind`, `bvar`, `share`, `cerror`, `semantics`, and MathML 1's `reln` and `fn` |
| Qualifiers | `lowlimit`, `uplimit`, `interval`, `condition`, `domainofapplication`, `degree`, `logbase`, `momentabout` |
| Arithmetic and algebra | `plus`, `minus`, `times`, `divide`, `power`, `root`, `abs`, `conjugate`, `arg`, `real`, `imaginary`, `floor`, `ceiling`, `quotient`, `rem`, `factorial`, `factorof`, `gcd`, `lcm`, `max`, `min` |
| Logic | `and`, `or`, `xor`, `not`, `implies`, `equivalent`, `forall`, `exists` |
| Relations | `eq`, `neq`, `gt`, `lt`, `geq`, `leq`, `approx` |
| Functions | `lambda`, `inverse`, `compose`, `ident`, `domain`, `codomain`, `image`, `piecewise`, `piece`, `otherwise` |
| Calculus | `int`, `diff`, `partialdiff`, `divergence`, `grad`, `curl`, `laplacian` |
| Sets | `set`, `list`, `union`, `intersect`, `in`, `notin`, `subset`, `prsubset`, `notsubset`, `notprsubset`, `setdiff`, `card`, `cartesianproduct` |
| Series and limits | `sum`, `product`, `limit`, `tendsto` |
| Elementary functions | `exp`, `ln`, `log`, and the 24 trigonometric and hyperbolic functions and their inverses |
| Statistics | `mean`, `sdev`, `variance`, `median`, `mode`, `moment` |
| Linear algebra | `vector`, `matrix`, `matrixrow`, `determinant`, `transpose`, `selector`, `vectorproduct`, `scalarproduct`, `outerproduct` |
| Constants | `integers`, `reals`, `rationals`, `naturalnumbers`, `complexes`, `primes`, `emptyset`, `exponentiale`, `imaginaryi`, `notanumber`, `true`, `false`, `pi`, `eulergamma`, `infinity` |

A `csymbol` of any other dictionary, and a `ci`, is drawn as its text or the markup in it: as a function before its arguments in parentheses where it is applied, and before its variables where it binds them. `cbytes` and `declare` draw nothing. The content dictionaries themselves are not consulted, nor is the `type` of a `ci`.

Parentheses go only where the meaning needs them: `a − (b − c)`, and `a + b − c` for a sum with a difference in it. A sum with a negative term is written as a difference.

The renderings are those that the specification suggests, except where another is easier to read:

- `divide` is a fraction, not a slash.
- `approx` is ≈, which is the usual sign, not ≃, and `scalarproduct` is a raised dot, which is not taken for a full stop.
- `inverse` is `f` with the exponent −1, without parentheses around that.
- `diff` and `partialdiff` have what they derive above the fraction's line only if it is a name or a function in parentheses. Anything longer goes after the fraction.
- `forall` and `exists` have a period, and not a colon, before the statement.
- `lambda` is written with the arrow ↦.
- `determinant` has bars around a `matrix` that is written out, and is `det` before anything else.
- `max` and `min` have their arguments in braces.
- `in` and `notin` with more than two arguments have commas between the members, and the sign before the set alone: `x, y ∈ S`.
- A function's name has a thin space before it in a product, and after the fraction of a derivative.

An operator with a number of arguments that it does not take is drawn as a function of those that it has, with its sign or its name. A constructor or a qualifier that is out of place is drawn as what it holds. An element that is not MathML is unsupported, as elsewhere.

[The language of the formula](#the-language-of-content-mathml) determines the names of operators written as words.

`id`, `href`, `mathcolor` and `mathbackground` on a content element apply to what is drawn for it, without parentheses added around it. On an operator's element they apply to its sign wherever it is repeated, except that the `id` is the first's alone. A `share` draws the element of the same formula that its `href` names. The copy has no `id`s, and a `share` of another document, or of an element that it is in, is drawn as its `href`.

#### The language of Content MathML

Content MathML supplies the words of a formula in its language. A `piecewise` has a word before each condition and one for the last case:

| Language | `piece` | `otherwise` |
| --- | --- | --- |
| English | if | otherwise |
| French | si | sinon |
| German | falls | sonst |
| Spanish | si | en caso contrario |
| Italian | se | altrimenti |

The following names are drawn for both the elements and their Strict Content MathML symbols. For example, the `range` of the `fns1` dictionary has the name of `codomain`.

| Element | English | French | German | Spanish | Italian |
| --- | --- | --- | --- | --- | --- |
| `true` | true | vrai | wahr | verdadero | vero |
| `false` | false | faux | falsch | falso | falso |
| `domain` | domain | domaine | Definitionsbereich | dominio | dominio |
| `codomain` | codomain | codomaine | Zielmenge | codominio | codominio |
| `image` | image | image | Bild | imagen | immagine |
| `median` | median | médiane | Median | mediana | mediana |
| `mode` | mode | mode | Modalwert | moda | moda |
| `gcd` | gcd | PGCD | ggT | mcd | MCD |
| `lcm` | lcm | PPCM | kgV | mcm | mcm |

Signs and conventional names such as `sin`, `log`, `lim`, `det`, `xor` and `NaN` keep their spelling. A `ci`, an unknown `csymbol` and Presentation MathML keep the text the author gave them.

The language is the first of these that has words:

1. **The markup's.** The nearest `xml:lang` counts, on the operator, `piece` or `otherwise` itself or on an element around it. Without the prefix, `lang` counts in the same way. An element with both has the language of `xml:lang`, as in [HTML](https://html.spec.whatwg.org/multipage/dom.html#the-lang-and-xml:lang-attributes).
2. **The style's.** An app sets `MathStyle.locale` to a `Locale` in Swift and Kotlin and a `CultureInfo` in C#, and `Style::locale` in C++, `Style::with_locale` in Rust and `locale` of `MMLStyle` in C to a tag.
3. **English.**

```swift
let style = MathStyle(fontSize: 17, color: color, locale: Locale(identifier: "fr"))
```

A tag is read [as speech reads one](#spoken-readings): in upper or lower case, and with the language alone where a region has no words of its own, so that `fr-CA` is French. A language without words, a malformed tag and one longer than 256 bytes are passed over, and never refuse a formula. An empty `xml:lang` takes back the one around it, so the style's language counts.

The language changes these words alone, and not the fonts, the direction of the text or the signs. A [reading](#spoken-readings) has the words in the language that it is read in, whatever `xml:lang` says. A reading in a vocabulary that an app adds for another language has them in English. A reading says the full names of `gcd` and `lcm`, such as “greatest common divisor” and “least common multiple” in English. An app that needs other words can supply them in Presentation MathML with `mi` for a name or `mtext` for a case label.

### Script shifts

`subscriptshift` and `superscriptshift` on `msub`, `msup`, `msubsup` or `mmultiscripts` set the least distance from the base's baseline down to the subscripts' baseline, and up to the superscripts' ([MathML 3 §3.4.1.2](https://www.w3.org/TR/MathML3/chapter3.html#presm.msub), [§3.4.2.2](https://www.w3.org/TR/MathML3/chapter3.html#presm.msup)). A length larger than the automatic shift replaces it; a smaller, negative or invalid one changes nothing. `em` and `ex` use the element's own font size, after its `mathsize` and `scriptlevel`. Percentages and unitless numbers are multiples of the automatic shift, so `150%` adds half of it.

The automatic shift includes the minimum gap between a subscript and a superscript, so each attribute moves its own script away from the base and leaves the other where it was. In `mmultiscripts`, the shifts apply to the scripts on both sides of the base. `munder`, `mover` and `munderover` do not take these attributes, including when `movablelimits` sets their scripts beside the base.

### Root indices

The index of an `mroot` goes in the gap between the tail of the sign and its long upstroke, half a rule's thickness above the tail. It is centered there: as far from the end of the tail as from the upstroke where the two are closest, whatever the shape of its last character. In a gap too narrow for that, as in a small sign, it is a rule's thickness from the upstroke. A short index such as 3 or *n* adds no width to the root. A longer one such as *n* + 1 also ends at the upstroke, and moves the sign over to make room.

MathML Core places the index by the font's `RadicalDegreeBottomRaisePercent` and `RadicalKernAfterDegree`, which can leave it touching the tail of a small sign and far from a tall one. Math Motif does the same when it has no outline of the sign to place the index by.

### Accents and braces

What stretches over or under a base does not reach past it. A bar covers the base but for 0.04 em at each end, or a sixth of the base's width if that is less, so that bars over neighboring letters stay apart: *A* with a bar beside *B* with a bar does not mean the same as one bar over *AB*. The letters are no farther apart than without bars. An arrow is made from the font's combining arrow, and it and a brace are that long too where the font's parts allow it, or up to as long as the base. Otherwise, and for hats and tildes, which come in a few lengths, it is the longest that fits, or the shortest there is over a narrow letter.

A base wider than the font's longest hat, tilde, caron or breve has that glyph stretched sideways, to the length of a bar. The thickness of its stroke stays as the font has it. It is 0.02 em taller for each em that it is longer than the font's glyph, up to 0.25 em, because at the font's height one over a long sum looks like a bar. A font with no longer forms of an accent has it at its natural size.

A hat, tilde or arrow with `stretchy="false"` that is an accent is the font's combining accent at its natural size.

The space between an accent and its base is the one the font is drawn for, so a dot or a bar stands farther from a letter than the point of a hat. Over a base, it is the distance from `AccentBaseHeight` up to the font's accent; under one, the distance that a glyph such as a brace or low line is below the baseline. In STIX Two Math a hat is 0.04 em from the base's ink, a tilde 0.05, a bar or dot 0.08, and an arrow 0.1. A glyph that the font does not make as an accent, such as a period, is the thickness of a fraction bar away. Over a base lower than a letter, such as a minus sign, an accent is as high as over an *x*.

MathML Core puts an accent against the ink of its base instead, where a dot or bar would run into the letter. It stretches a bar or an arrow to the full width of the base, where it joins the one beside it, and takes the next longer size of what cannot be that wide, which can stick out on both sides. It has no hat or tilde longer than the font's longest, which in the middle of a wider base seems to belong to the few letters under it. An arrow that is itself the base, with labels over or under it, is at least as long as they are.

### Underscript and overscript alignment

`align` on `munder`, `mover` or `munderover` takes `left`, `center` (the default) or `right` ([MathML 3 §3.4.4](https://www.w3.org/TR/MathML3/chapter3.html#presm.munder)) and applies to every script of the element. The sides are physical in both directions.

- `left` and `right` line up that edge of the base's box and of each script's box. A script wider than the base extends past the base's other edge.
- Centered limits lean with a large operator's italic correction, and a centered accent sits on the base glyph's attachment point. `left` and `right` apply neither offset.
- A stretchy script or base still stretches to the other parts, as [below](#accents-and-braces), then aligns as any other.
- Movable limits outside display style are placed as subscripts and superscripts, which `align` does not affect.
- Any other value centers.

### Defaults from `mstyle` and `math`

An attribute on `mstyle` is the default for every element within it that has the attribute and does not set it, as [MathML 3 §3.3.4](https://www.w3.org/TR/MathML3/chapter3.html#presm.mstyle) defines. `math` accepts the same attributes ([§2.2.1](https://www.w3.org/TR/MathML3/chapter2.html#interf.toplevel.atts)), including `scriptsizemultiplier` and `scriptminsize`. An element's own attribute wins, then the nearest `mstyle`, then `math`. Spoken readings and line breaking follow the same values as the drawing.

```xml
<math><mstyle linethickness="4px"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle></math>
```

A default wins over the operator dictionary and over what an element derives from its contents or place, such as whether an operator stretches or a script is an accent. `mstyle` defaults for operators also apply to the fences and separators of `mfenced`.

These are not passed down, or only to some elements:

- `width`, `height` and `depth` apply to `mspace` alone, not to `mpadded`, `mtable` or `mglyph`.
- `lspace` applies to `mo` alone, not to `mpadded`.
- `align` applies to `munder`, `mover` and `munderover`, not to `mtable` or `mstack`.
- `rowalign`, `columnalign` and `groupalign` apply to `mtable`, not to `mtr`, `mlabeledtr`, `mtd` or `maligngroup`.
- `displaystyle` does not reach within an `mtable`: without its own `displaystyle="true"`, a table's cells are not in display style, whatever surrounds it ([§3.5.1](https://www.w3.org/TR/MathML3/chapter3.html#presm.mtable)).
- `voffset`, `index`, `src`, `alt`, `actiontype` and `fontfamily` on `mglyph` are never passed down.
- `mathbackground` fills the `mstyle`'s own box.
- A [`style`](#css-in-a-style-attribute) is inherited as CSS says, not passed down.
- `display`, `maxwidth`, `overflow`, `altimg`, `alttext` and the other attributes of `math` alone are not defaults for anything.
- The named space attributes, such as `thickmathspace`, are constants: setting one has no effect.

A value that the element cannot read acts as it would on the element itself: an invalid `linethickness` on the nearest `mstyle` draws the standard rule. What is passed down is [bounded](#bounds).

### Script sizes

Each script level multiplies the size by `scriptsizemultiplier`. Without one, scripts take the sizes that the font's MATH table gives, and the carries of `mscarries` are at 0.6 of the text. How small scripts can get depends on what the markup sets:

| Set on or around the scripts | Least size |
| --- | --- |
| Neither attribute | 0.6 of the formula's font size, and no less than 8 points |
| `scriptsizemultiplier` | 8 points |
| `scriptminsize`, with or without a multiplier | `scriptminsize` |

[MathML 3 §3.3.4.2](https://www.w3.org/TR/MathML3/chapter3.html#presm.mstyle) gives `scriptminsize` the default `8pt` whatever the size of the text. The 0.6 departs from it for legibility: scripts of scripts, and the carries in a script, stay readable beside large text. A multiplier is the author's own choice of size, so the 0.6 does not limit it. The default is 8 of the engine's points, which `scriptminsize="8px"` also gives; a written `8pt` is [10.67 points](#line-breaking).

- `math`, `mstyle` and `mscarries` take `scriptsizemultiplier`, and everything within them inherits it. `math` and `mstyle` take `scriptminsize`.
- A multiplier must be above 0.1 and at most 10. Any other value, or one on another element, has no effect on the least size either.
- Any valid multiplier replaces the 0.6, also a large one: at 0.9, each level is 0.9 of the one around it until 8 points.
- A multiplier within scripts applies to the levels inside its element, starting from the size drawn there. The scripts around it keep their size.
- Text already smaller than the least size keeps its size in scripts, so a script is never enlarged to reach it.

### Colors

`mathcolor`, `mathbackground`, their deprecated spellings `color` and `background`, and the colors of [a `style`](#css-in-a-style-attribute) take the same values, in upper or lower case:

- `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`
- `transparent`, the HTML 4 names, `grey`, `magenta`, `cyan` and `orange`
- `rgb()` and `rgba()`, which are two names of one function, as [CSS Color 4](https://www.w3.org/TR/css-color-4/#rgb-functions) defines it

| `rgb()` with | Example | Components |
| --- | --- | --- |
| Commas | `rgb(0, 0, 255)`, `rgba(0%, 0%, 100%, 0.5)` | three numbers up to 255 or three percentages, then an opacity if wanted |
| Spaces | `rgb(0 0 255)`, `rgb(0 0% 255 / 50%)` | numbers, percentages and `none` in any mixture, then a slash and an opacity if wanted |

An opacity is a number from 0 to 1 or a percentage. A component out of range is the nearest one in it, and `none` is 0. A color that is malformed, that uses other CSS, such as `calc()`, `hsl()` or a comment, or that is longer than 256 bytes has no effect.

### CSS in a `style` attribute

These declarations of a `style` attribute are drawn, on any element that takes the attribute named beside them:

| Property | Values | Drawn as |
| --- | --- | --- |
| `color` | [a color](#colors) | `mathcolor` |
| `background`, `background-color` | such a color alone; `none` for `background` | `mathbackground` |
| `font-size` | a length with a unit (`em`, `ex`, `px`, `pt`, `pc`, `in`, `cm`, `mm`, `q`), a percentage, `smaller` or `larger` | `mathsize` |
| `font-weight` | `normal`, `bold` | the bold letters of the variant in effect |
| `font-style` | `normal`, `italic` | the italic letters of the variant in effect |
| `font-family` | [a list of fonts](#fonts-named-in-markup) | the font of the text |

```xml
<math><mrow style="color: blue; font-weight: bold"><mi>x</mi><mo>+</mo><mn>1</mn></mrow></math>
```

There is no CSS engine: style sheets, `class`, `inherit`, other properties and other values have no effect. A declaration that is unknown or malformed is ignored by itself, and the others count. The last declaration of a property counts, and one marked `!important` before it. The first 4,096 bytes of a `style` are read.

- **Precedence.** A `style` overrides `mathcolor`, `mathbackground` and `mathsize` on the same element, and their deprecated spellings. In [MathML Core §2.1.5](https://www.w3.org/TR/mathml-core/#legacy-mathml-style-attributes) those attributes are presentational hints for `color`, `background-color` and `font-size`, which a `style` outranks. An attribute on an element within overrides what the element inherits.
- **`mathvariant`.** Core makes `mathvariant` a hint for `text-transform`, which is not the weight or the slant, so they combine. In `<mi mathvariant="normal">A</mi>` within `font-weight: bold`, the letter is bold and upright, and a script letter there is bold script. `font-weight: normal` and `font-style: normal` take away the weight or the slant in effect at the element, including that of its own `mathvariant`, so that a `style` wins there too. They change nothing about a `mathvariant` within the element.
- **Automatic italics.** The slant of an `mi` of one letter is no `font-style` in Core ([§3.2.2](https://www.w3.org/TR/mathml-core/#the-mi-element)), so `font-style: normal` leaves it. Use `mathvariant="normal"` for an upright letter.
- **Inheritance.** What is within the element inherits everything but the background, which fills the element's own box. A `style` on an `mglyph` sets its background alone, as its other attributes do.
- **Weight and slant.** They change the characters that `mathvariant` has bold or italic forms of, and slant [digits](#italic-digits). Operators such as `+`, and other characters without such forms, are drawn as they are.

Readings do not depend on a `style`.

### Table sizing and spans

Tables honor `rowspan` and `columnspan` using the [MathML 3 table model](https://www.w3.org/TR/MathML3/chapter3.html#presm.mtd). Overlapping requests advance to the next vacant rectangle in source-column order. Rows with only top, bottom or center alignment use a midpoint baseline. Ordinary labels contribute to row height. Shorter rows leave empty slots. A spanning cell measures and aligns within all its tracks and their internal spacing. Single-track cells set initial track sizes; a spanning deficit is shared equally across its tracks. Baseline-aligned row spans anchor to the first row and distribute any missing depth across covered rows. `top`, `bottom` and `center` align within the full spanning rectangle. Labels have an independent gutter and may span rows without consuming main-grid positions. Internal solid and dashed rules stop at spanning rectangles, including their share of adjacent gaps; rule caps and frames stay inside table bounds. See [bounds and malformed-span handling](#bounds-and-limitations).

`equalcolumns="true"` solves a common track width from every cell's full spanning interval, including internal gaps. `equalrows="true"` gives every row the same total height after baseline/axis and spanning constraints; extra height is shared above and below its baseline. Gaps and frame padding remain separate from track sizes.

Tables honor `width="auto"` or a nonnegative absolute, `em`, `ex`, percentage or unitless length. Percentages and unitless table widths refer to the finite available line width, including an authored `math maxwidth`; without one they remain automatic. The desired table width includes gaps and frame padding; labels are [beside it](#equation-labels) and do not participate in column percentages. The combined drawing is capped by the local host budget. `columnwidth` lists repeat their final entry in source-column order, including RTL tables. `auto` measures content, fixed lengths reserve at least that length, percentages request a share of the entire table width, and `fit` divides remaining space equally. With no authored table width, `fit` fills a finite local budget. Without a finite budget or table width `fit` is `auto`. Explicit column lengths also cause line wrapping in an otherwise unbounded layout. Content minima and fixed column floors take precedence over desired width and host budgets: unbreakable content overflows rather than clips. Percentage preferences are reduced toward content minima when oversubscribed. Equal columns use the largest fixed or content constraint; alignment groups can raise those minima. Extra desired width goes to `fit`, then `auto`, then all columns. Invalid or negative sizing values are automatic; normal length bounds still apply.

A whole-cell embellished operator stretches vertically against eligible cells in its covered rows or horizontally against eligible cells contained in its column interval. Compound cell content retains ordinary row stretching. Explicit operator stretch and size attributes apply; neighbors crossing the covered interval do not supply a stretch target. `mathbackground` on `mtr` and `mlabeledtr` fills the row across its columns and the gaps between them, behind the cells' own backgrounds, and reaches over a label beside the table. The space that `rowspacing` puts between rows stays clear. Label `columnspan` remains independent of the main grid.

### Equation labels

The label of an `mlabeledtr` is at the side of the table that `side` says. It counts neither for the place of an equation nor for that of the rows without a label ([MathML 3 §3.5.3.1](https://www.w3.org/TR/MathML3/chapter3.html#presm.mlabeledtr)), except where it would be in the way. What follows is about a table with the width of the line: one with `width="100%"`, as LaTeX's `\tag` has it, or with a `fit` column. The labels are at the end of the line.

- **Equations centered by themselves.** In a table of one column whose cells are all centered, without alignment groups, as `gather*` and `\tag` make it, each row is centered on the whole line. A row that would be nearer to its label than `minlabelspacing` moves away from it alone, only as far as it must. The rows of a column would otherwise move together, but the eye takes in the rows with their labels, and moving them all leaves too much space beside the labels of the others.
- **One aligned equation.** Rows that line up move together, only as far as the label that is most in the way needs, and are centered on the line otherwise. They are the rows of any other table of one column, and of two columns without `columnwidth` or `equalcolumns` that have no `columnspacing` between them and are aligned toward each other, the one on the left to the right and the one on the right to the left, as `align*` makes them for one equation on a row. A cell that spans both columns makes it a table of another kind.
- **Equations beside each other, and any other table of several columns.** The columns share the width that the widest label and `minlabelspacing` leave, so that the equations are evenly spaced and none is close to a label. The specification centers these on the whole line too, which puts the last equation against its label.
- **A row too wide for the line and its label.** It wraps to the width that its label leaves, and is centered as far as the label lets it. Rows that line up wrap to what the widest label leaves. A row without a label may be as wide as the line where it is centered by itself, and in one aligned equation whose rows all fit unbroken.
- **Beside and not below.** The specification suggests that a label in the way of its row moves down. On one line with its equation it is easier to find, and the formula is less tall. For a label that may move, use `leftoverlap` or `rightoverlap`.
- **A narrower table.** With another `width`, the labels are outside of the table if the line has room for them there. If not, they are at the end of the line, and the rows are placed in the table's width by the same rules.
- **A table without a width, or without a maximum width of the line.** The labels are right beside the table, `minlabelspacing` from it.
- **A table with a `frame` or `rowlines`.** Its labels are outside of the lines, and it has the width that they leave: a label inside a frame would look like a cell.

`leftoverlap` and `rightoverlap` place the labels as `left` and `right` do where the rows are whole with the labels beside them, as they always are without a maximum width. Otherwise the labels are at the edge of the table, above their row for `top` alignment and below it for any other, separated by `minlabelspacing`. The bounds of the formula include them.

### Operator spacing and stretching

Layout follows MathML Core with TeX's choices where it leaves room: a unary minus after `=` or `(`, and a delimiter factor and shortfall so `f(x)` keeps plain parentheses. Text is an operand to the operators beside it, so a word equation (`<mtext>` operands) is spaced like any other. A label on a stretchy arrow is placed by the MATH table's StretchStack constants as OpenType defines them, with the shifts from the baseline ([w3c/mathml-core#121](https://github.com/w3c/mathml-core/issues/121)); Core's text has them from the arrow's ink, which sets the label far too high with STIX Two Math. An operator with nothing beside it (alone in `math`, a table cell or a radicand) is not padded with the dictionary's spacing, as TeX sets a lone atom, where Core pads it. An `lspace` or `rspace` written on it is applied. Between a function's name and its argument, U+2061 has a thin space, also in scripts and none before a bracket, as in TeX: Core has none there, which runs `sin` and `x` together. An `rspace` written on it is applied instead.

An operator with scripts, limits, a denominator or padding is spaced as a whole: its `lspace` and `rspace`, or the dictionary's spacing, go around all of it, and a script sits as close to the operator in an `mrow`, `mstyle` or `mpadded` as to a bare one ([MathML 3 §3.2.5.7](https://www.w3.org/TR/MathML3/chapter3.html#presm.mo)). A word equation in an `mrow` of its own is the exception: MathML 3 counts `mtext` as space-like, which would put the space of the `=` in "speed = rate" outside the words, so on a side where the operator has text its space stays between the two. Operators in scripts take no space from the dictionary, except large ones, as in TeX. An operator in the numerator of an inline fraction is as small as in a script, but spaces the fraction as it would outside one, in proportion to its own size, as Core measures an operator's font-relative space.

Three dots between two factors, `…` or `⋯` with no sign beside them as in `<mi>d</mi><msub><mi>x</mi><mn>1</mn></msub><mo>…</mo><mi>d</mi><msub><mi>x</mi><mi>n</mi></msub>`, are placed as far from the ink before them as from the ink after them. Core puts them against the two boxes, and boxes hold unequal space: a subscript is followed by some, and a `T` or a superscript leans over the first dot, so that the dots look closer to what follows. The distance is from the first and the last dot to the nearest ink in any direction. The dots move by at most 0.05 em, as farther would crowd them under a letter such as a `V` after them, and the row keeps its width. Dots beside an operator, a delimiter, a comma, text or a space stay where Core puts them, and so do dots with an `lspace` or `rspace` of their own.

## Line breaking

Pass `maximumWidth` to wrap a block. For a formula that starts partway through a line, also pass `firstRowMaximumWidth` and draw the rows individually. For example, if a 320-point column has 90 points left on the current line, use the following widths.

```swift
let inline = try MathLayout(formula, style: style, maximumWidth: 320, firstRowMaximumWidth: 90)
```

[LineBreaking.swift](examples/LineBreaking.swift) shows how to draw each row at its own baseline. Check `widestUnbreakableWidth` before clipping a narrow column.

The top-level `math` element's `maxwidth` is honored by default, following [MathML 3 §2.2.1](https://www.w3.org/TR/MathML3/chapter2.html#interf.toplevel). It can narrow the host's `maximumWidth` and `firstRowMaximumWidth`, never enlarge either. Without `maxwidth`, each host budget keeps its existing meaning; the first-row budget can differ from the remaining rows' budget. For example, with host widths of 200 and 80, `maxwidth="120px"` allows 80 points on the first row and 120 on subsequent rows. `maxwidth="300px"` leaves both host budgets unchanged.

Lengths use the engine's coordinates (one point equals one CSS pixel): `px`, `pt` (4/3 points), `pc` (16 points), `in` (96 points), `cm`, `mm`, and `q` (a shared length parser extension) are absolute. `em`, `ex`, and MathML named spaces use the root's effective font after its `mathsize` and `scriptlevel` apply. Percentages and unitless multiples refer to the host's `maximumWidth`, before any authored cap, not its first-row budget or the formula's natural width. With no finite host width these relative values are ignored, except zero; absolute and font-relative lengths can still cause wrapping. These interpretations follow [MathML 3 §2.1.5.2](https://www.w3.org/TR/MathML3/chapter2.html#type.length).

Missing, invalid, negative, or nonfinite authored values leave the host budgets unchanged. Zero is accepted: breakable units get separate rows, and any positive-width unbreakable unit overflows, as it would with a zero host width. Widths above the engine's 50,000-point extent bound are treated as unbounded; no larger formula could fit within that bound. `maxwidth` on other elements is ignored. `widestUnbreakableWidth` still reports the formula's feasible minimum, independently of the authored cap, so a host can detect overflow. Remove or enlarge a smaller authored cap before retrying at that reported minimum. `overflow` preferences for scrolling, eliding, truncating or scaling remain the host's responsibility.

### Break opportunities and row geometry

- **Where it breaks.** Where the markup says (`linebreak="newline"`, at any width), and otherwise at operators ranked by the operator dictionary: at a relation sooner than at `+` or `−`, and there sooner than at `×` or an invisible times, with a penalty for each level of nesting. Never before a sign, after an opening fence, before a closing fence, or between a function and its argument. Separators break after; other operators start the next row and keep their spacing.
- **How deep.** Inside nested `mrow`, `mstyle` and `mfenced`, and inside the base of a script. A bracket pair split across rows keeps one size; a pair wholly on one row shrinks to that row's content after the breaks are chosen. Long `mtext` wraps at its logical U+0020 spaces. Arabic, Hebrew and mixed direction text are resolved and shaped for each selected line from the full token paragraph (wrapping needs the whole paragraph's context and physical geometry). Numbers, punctuation, neutral characters and directional controls retain that paragraph context; no-break spaces keep adjacent words together. An inherited `dir="rtl"` or `dir="ltr"` sets the text paragraph direction. Text with inline images and decorated `alt` fallbacks retains one logical paragraph too: atomic image attachments are placed alongside the text's per-line visual runs, while decorated fallback text keeps its local background. Images keep source ownership, logical dimensions and `valign`; edge whitespace and token alignment marks survive the selected logical ranges. A table wider than the line narrows its columns and wraps its cells, including spanning cells within their combined track widths and internal gaps. Alignment groups and embedded text marks survive cell breaks; all fragments of a source group share one horizontal shift, with [defined span scopes and minimum-width measurements](#wrapping-and-spans). Fraction parts, radicands and `menclose` contents wrap the same way. With `top` or `bottom` alone, a `menclose` breaks as an under/over base does, with a line over or under its part of every row. `mpadded`, `mphantom`, `merror` and background-bearing rows/tokens also flow across host rows. Explicit padding geometry is reapplied to each fragment; phantoms keep its spacing while drawing nothing. Each error fragment has its own frame, and each background fragment fills its own content rectangle. Eligible under/over bases repeat their attached annotations on every base fragment, with stretchy annotations resized to that fragment. See the fragmentation policy below and the remaining [atomic structures](#limitations).
- **Attributes** (MathML 3 §3.1.7): `linebreak`, `linebreakstyle`, `linebreakmultchar`, `lineleading`, `indentalign`, `indentshift`, `indenttarget` and their `first`/`last` forms, on `mo` and `mspace` or inherited from `mstyle` and `math`. The sign that `linebreakmultchar` shows has the style of its `mo`, such as its `mathcolor`, `mathbackground` and `mathsize`. Where the `mo` is the operator of other elements, such as an `mstyle`, a `semantics`, an `mpadded` or an `msub`, they are drawn around the sign as around a visible operator. A `mathbackground` on one of them fills the box it has with the sign in it: the background of an element is that of its bounding box (MathML 3 §3.1.10), and an `mphantom` keeps the sign's room and hides it. An operator that `linebreakstyle="duplicate"` repeats, or its sign, starts the new row inside every element that holds it, as other content that continues there: each has its `mathbackground`, padding or frame around what it has on that row, which may be the operator alone. An underscript or overscript is not drawn again for an operator that only ends its base. The `mo`'s `lspace` and `rspace` do not apply to it: they are set for an operator that is not seen, often to 0, and a sign without space runs into its operands. Unless they say otherwise rows align left, and a display formula indents the rows after its first by one em.
- **Rows.** `rows` gives each row's `origin` (its baseline's left end, relative to the layout's), `width`, `ascent` and `descent`. The layout's baseline is its first row's, so `descent` reaches down through the last row. Each row's box covers its own ink. A row's `elements` are the [boxes of its marked elements](#element-boxes).
- **Clipping.** A box covers the ink as it is laid out; rasterized, it can fall outside. A baseline can move by half a pixel onto the pixel grid, and smoothing then colors every pixel that a glyph touches. A host that clips to a layout's or a row's box leaves the margin in [the contracts](#contracts) around it. In a Core Graphics bitmap context, a host can instead turn off `setShouldSubpixelQuantizeFonts` and `setShouldSmoothFonts` before drawing.
- **Too wide anyway.** A unit that cannot break (a long number, a wide radical) makes its row overflow. `widestUnbreakableWidth` is the narrowest `maximumWidth` at which none does; when it is more than the line, scale the formula.
- `axisHeight` is the math axis's height above the baseline, for centering rows as a table does.

RTL mathematical rows retain source-order break decisions and draw each selected line from right to left, preserving the orientation and bidi shaping of each token. Opposite-direction rows resolve their own breaks and remain atomic to the outer paragraph. Physical left/right indentation and ID targets use the final drawn coordinates. RTL script boxes retain their staged LTR base-row geometry and resolve those rows internally, keeping forced breaks and scripts on the final base fragment. Token bidi direction remains inherited. Retained LTR text words in RTL formulas are measured as drawn blocks, with assembly charged to the shared text-work budget; formula-only candidates retain their constant-time ink summaries. See [alignment groups](#table-alignment-groups) for the table-specific policies.

### Indentation targets

[MathML 3 §3.2.5.2.3](https://www.w3.org/TR/MathML3/chapter3.html#presm.op.indent) defines `indentalign="id"` as physical left-edge alignment to `indenttarget`. The referenced element must precede the reference; a renderer may use `auto` when the element's position does not permit alignment. The specification permits targets in `mphantom` and outside the current `math`. This API receives one formula, so it has no coordinates for another formula. Phantoms retain the geometry they would have drawn.

Within that formula, unique IDs in nested rows, selected `semantics`/`maction` branches, decorated wrappers and script arguments can be targets for following lines of the enclosing paragraph. Opposite-direction rows wrap independently and export their final placed target coordinates. Coordinates include internal first/last-line indentation, center/right alignment, ink coverage, script shifts, explicit negative padding offsets and resized fences. For example:

```xml
<math>
  <mspace width="20px"/>
  <mrow dir="rtl">
    <mspace width="20px" height="4px"/>
    <mspace linebreak="newline" indentshiftlast="6px"/>
    <mspace width="3px"/>
    <mspace id="target" width="7px" height="4px"/>
  </mrow>
  <mspace linebreak="newline" indentalign="id" indenttarget="target"/>
  <mspace width="5px" height="4px"/>
</math>
```

The target is on the independently wrapped row's second baseline, at physical x = 26 points in the enclosing formula. The following host line begins at that same x. Nested output lines remain within their containing host row: every target must belong to an earlier host output row and have a final baseline above the receiving line. A target placed higher as a superscript on the receiving host row does not create an earlier output line. Source order alone cannot make a same-line or later-line target eligible.

Missing, duplicate, same-line, later-line and inadmissible references use `auto`; unselected branches supply no anchors. IDs inside fractions, radicals, table cells, elementary stacks and under/over arguments remain in their own argument frames. References from an independently wrapped paragraph back out to a different receiving frame are not resolved. IDs on the complete structural element itself remain eligible in its enclosing paragraph.

Placed metadata is retained as a balanced tree, translated during box assembly and walked iteratively. ID lookup uses the existing logarithmic predecessor index. Final targets are resolved once after selected rows, fences and center/right placement are known. Internal or unbounded center/right alignment uses the widest provisional row as a fixed frame; an ID continuation may extend the returned width beyond that frame. Recomputing the frame could move its target indefinitely, so it is never retried to a fixed point.

### Wrapper fragmentation

Wrapper fragmentation is local to each selected host row. Nested wrappers rebuild from the inside out after text shaping, surrounding only their own contiguous content rather than neighboring formula items. For explicitly authored `mpadded` geometry, absolute lengths apply to every fragment; percentages, multiples, relative changes and `width`/`height`/`depth` pseudo-units resolve against that fragment's unpadded content. The fragment's horizontal advance then places following items; its ink remains covered even for negative offsets or a declared width smaller than its content. A zero/no-op authored value follows the same policy. Under/over annotations repeat on eligible breakable row bases; their annotation arguments remain whole. Operator bases, movable limits, numeric tokens and script annotations retain their boundaries. Opposite-direction rows use their own internal paragraph frame.

## Element boxes

Each row reports where it draws the elements that the markup marks: those with an `id` or an `href` that is not empty. [MathML 3 §6.4.4](https://www.w3.org/TR/MathML3/chapter6.html#interf.link) makes any element with an `href` a link, so an app follows a click by [finding the elements at the point](#elements-at-a-point). The same boxes let an app outline a part of a formula, as assistive technology does for its cursor.

`row.elements` lists the row's marked elements in document order, a parent before what it contains. Each has the element's `id`, its `href` and its `frame`. A missing or empty attribute is `nil`, and `href` is the text of the attribute as written. [The parser](#supported-markup) reads `xml:id` as `id` and `xlink:href` as `href`. Ids that repeat are each reported.

A frame is from the left end of its row's baseline, as the row's own box is. It is the box the element was laid out in (its width, ascent and descent), made larger where its ink goes outside: an italic letter's frame holds its overhang, so the frames of neighbors can overlap.

| Binding | Elements | Frame |
| --- | --- | --- |
| Swift | `row.elements` | `CGRect`, y up |
| Kotlin | `row.elements` | `RectF`, y down |
| C++ | `row.elements` | `math_motif::Rect` from its left and top, y down |
| C# | `row.Elements` | `RectangleF`, y down |
| C | `mml_layout_elements` | `MMLRect` from its left and bottom, y up |

- **One box for each line.** An element has a box wherever its `mathbackground` would be painted. An `mrow` that breaks over rows has a box in each row that draws part of it. One inside a part that wraps, such as a numerator, a radicand or a table cell, has a box for each line of that part, all in the row that holds the part. An `mtext` that wraps has a box for each of its lines. A fraction, a root and a table each have one box.
- **Table rows.** An `mtr` or `mlabeledtr` has the band of its row across the table, made larger to cover its cells and its label.
- **Repeated operators.** An operator with `linebreakstyle="duplicate"` that breaks a line is in both rows, with a box in each. So is every element that holds it, though nothing else of the element may be in the second row. An invisible times that a break shows as its `linebreakmultchar` has the box of that sign.
- **Elementary math.** `msrow`, `msgroup`, `mscarries`, `mscarry`, `msline` and the numbers of a stack have the boxes of their digits and rules.
- **No box.** An element has no box in a row that draws nothing of it: content of an `mphantom`, a child of `maction` that is not selected, an annotation, an invisible operator, and an `mspace` or an empty `mrow` without a background. A [blank](#blanks) has one. An `mglyph` inside a token has no box of its own: mark the token.

Marking changes neither the layout nor what is drawn, and a formula without a marked element has no `elements`. To have the boxes of every element, see [links to the source](#links-to-the-source).

### Elements at a point

A layout finds the elements at a point, over all its rows. It takes the origin that the formula is drawn at, in the coordinates that the binding draws in, and a distance that the point may be from a box: a script is smaller than a finger.

```swift
let layout = try MathLayout(formula, style: style, maximumWidth: 320)
layout.draw(in: context, baselineOrigin: baseline)

/// The link at `point`, which is in the coordinates of `context`.
func link(at point: CGPoint) -> String? {
    layout.elements(at: point, within: 12, baselineOrigin: baseline).lazy.compactMap(\.element.href).first
}
```

| Binding | Lookup | y |
| --- | --- | --- |
| Swift | `layout.elements(at:within:baselineOrigin:)` | Up |
| Kotlin | `layout.elementsAt(x, y, distance, originX, originY)` | Down |
| C++ | `layout.elements_at(x, y, distance, origin_x, origin_y)` | Down |
| C# | `layout.ElementsAt(x, y, distance, originX, originY)` | Down |
| C | `mml_element_boxes_at`, with the boxes of `mml_layout_element_boxes` | Up, from the baseline origin |
| Rust | `DisplayList::elements_at` | Up, from the baseline origin |

Without a distance only the boxes that hold the point count, and without an origin the point is from the layout's baseline origin. Each result has the element, the row whose box was found, by its place in `rows`, and how far the point is from that box: 0 in it and on its edges.

- **Order.** The closest is first. Of boxes that are as close, that of the element later in the document is first. An element is so before those that hold it, and where the boxes of neighbors overlap, the later neighbor is first.
- **Near a small part.** A box that holds the point is closer than one beside it. With the boxes of every element, a point beside an exponent therefore finds the `msup` and the `math` around it first, and then the exponent. An app that wants the smallest part takes the first element of the kind it looks for, such as one with an `href` or a token.
- **Which elements.** Those that `row.elements` lists: the ones with an `id` or an `href`, and every element when the style has [links](#links-to-the-source). A formula with neither finds nothing.
- **Table cells.** The box of an `mtd` is that of its content. A point in the empty part of a cell finds the `mtr` and the `mtable`.
- **Several boxes.** An element that breaks over rows, or that is repeated where a line breaks, is in the result once, with its closest box.
- **Right-to-left formulas.** A point is a place in the drawing, whatever the direction of the formula. The order is that of the document.
- **Numbers that are no place.** A point that is not finite finds nothing, and so does a distance that is negative or not a number. An infinite distance finds every element, the closest first.
- **Ink outside a box.** A lookup knows the boxes and not the ink. The `crossout` of a carry is drawn over the digit below it, outside the box of its `mscarry` or `mscarries`, and a `mathbackground` in a cell with `maligngroup` can be wider than the box of its element. A point there does not find that element.

A lookup goes through the boxes once and sorts those that it finds. It can run on any thread. In C#, it throws `ObjectDisposedException` once the layout is disposed.

### Carets and selections

Request character links when laying out the formula. Each caret has an element index in document order,
an offset in that element's text, a zero-based row and a vertical line of zero width. Offsets count
UTF-8 bytes in Rust and C++ and UTF-16 units in Swift, Kotlin and C#. C follows `links_are_utf16`.
The line and the selection rectangles are relative to the first baseline in the same units and direction
as drawing. Translate them by the origin of the drawing. Give the line a stroke width when drawing it.

```swift
let stops = layout.carets
if let index = layout.nearestCaret(at: point, baselineOrigin: baseline) {
    let line = stops[index].line.offsetBy(dx: baseline.x, dy: baseline.y)
    let highlights = layout.selectionRects(from: 0, to: index)
    // Draw the caret at line.minX from line.minY to line.maxY.
    // Translate each highlight by baseline before filling it.
}
```

| Host | Stops | Index nearest a point | Rectangles |
| --- | --- | --- | --- |
| Kotlin | `layout.carets` | `layout.nearestCaret(x, y)` | `layout.selectionRects(anchor, focus)` |
| C++ | `layout.carets()` | `layout.nearest_caret(x, y)` | `layout.selection_rects(anchor, focus)` |
| C# | `layout.Carets` | `layout.NearestCaret(x, y)` | `layout.SelectionRects(anchor, focus)` |
| Rust | `let map = layout.carets(&root);` then `map.stops()` | `map.nearest(point, false)` | `map.selection(anchor, focus)` |
| C | `mml_carets` | `mml_nearest_caret` | `mml_selection_rects` |

In Rust keep the tree passed to layout. In C pass the boxes obtained with `mml_layout_element_boxes`
to all three functions. A null output buffer gives the count so the caller can allocate storage.
A nearest index of `SIZE_MAX` means that there is no match. Rust and C measure y upward, Swift upward
and the other bindings downward.

Keep the anchor index while dragging. Move the other index forward or back by one in the array,
in reading order even for right-to-left formulas. A number or text has stops between shaped clusters.
An identifier such as `sin` moves as a unit. An empty box has one stop. At a wrap the same text boundary
can have a line on either row. A selection between those two lines alone is empty. The lookup measures
distance to the vertical line. At a tie it favors the left, or the right with the preference set.
Two coincident edges use the earlier or later stop respectively. Keep indices only for this layout.
A nonfinite point yields no index. Reversed selections cover the same boxes. Invalid indices give no boxes.

## Blanks

A blank is room in a formula for something that the app puts there itself, such as a text field for an answer. It is an `mpadded` with an `id`, a `width`, a `height` and a `depth` around an empty `mi`:

```xml
<math>
  <mn>3</mn><mo>+</mo>
  <mpadded id="addend" width="2em" height="0.8em" depth="0.3em"><mi/></mpadded>
  <mo>=</mo><mn>7</mn>
</math>
```

In LaTeX the same formula is `3+\mathblank{addend}{2em}{0.8em}{0.3em}=7`. [LaTeX input](#latex-input) describes the command.

- **Size.** `height` is the part over the baseline and `depth` the part under it. The formula makes room for the whole box as it does for something drawn there: parentheses around the blank grow with it, and a line breaks before a blank that does not fit. A length in `em` follows the size of the text where the blank is and is smaller in a script. A length in `pt` is the same everywhere.
- **Place.** [`elements`](#element-boxes) of a row has the blank with its `id` and its frame, though nothing is drawn there. The frame is where the app puts its own view. It goes with the blank when the formula breaks over rows, and into fractions, scripts, roots and table cells.
- **What is none.** An `mpadded` that lacks any of the four attributes, or whose child is anything but one empty `mi`, is not a blank, and neither is one that is not shown, as in an `mphantom`. It has no box if it draws nothing.

[Blanks.swift](examples/Blanks.swift) is a SwiftUI view with a text field in each blank. A blank is [read](#blanks-in-a-reading) in words that the app chooses.

## Links to the source

A layout can say what each thing that it draws is drawn for, and a parser can say where in the markup that is. An app uses this to select in a formula, to highlight in an editor what the pointer is over, to color one symbol, or to move a cursor through a formula. It is off unless the style asks for it, and it changes neither the layout nor the drawing.

```swift
let source = try MathSource(latex: latex)
let style = MathStyle(fontSize: 20, color: color, links: .characters)
let layout = try MathLayout(source.node, style: style, maximumWidth: 320)

for row in layout.rows {
    for link in row.links {
        // The LaTeX that the glyph, rule or other thing in `link.frame` was made from.
        let markup = link.text.flatMap { source.range(ofText: $0, inElement: link.element) }
            ?? source.range(ofElement: link.element)
    }
}
```

`links` of the style has one of three values:

| `MathLinks` | `row.elements` | `row.links` |
| --- | --- | --- |
| `off`, the default | Elements with an `id` or an `href` | Empty |
| `elements` | Every element with a box | One for each thing drawn, to its element |
| `characters` | Every element with a box | One for each glyph, or for the glyphs that draw one character, to its element and the part of the text that it draws |

Kotlin writes the values in capitals, C# with a capital first letter, and C as `MML_LINKS_OFF` and so on. [What links cost](performance.md#links-to-the-source) has the time and the memory of each.

### How an element is named

An element is named by its place in document order: the root is 0, its first child 1, and so on through every element of the tree, with annotations and children that are not drawn. `index` of an element box and `element` of a link are such places. An app that walks its tree in the same order finds the node, whether a parser made the tree or the app did. A node that is in a tree twice has a place for each.

The names are of the tree that was laid out, not of what the layout makes of it:

- **LaTeX** is parsed to a tree of MathML elements, and those are what the places count.
- **What the layout adds** belongs to the element it is added for. The brackets and separators of an `mfenced` are its own, the quotation marks of an `ms` are its own, and a sign that [Content MathML](#content-mathml) is drawn with is of the operator that it is made from, or of the element around it.
- **`semantics` and `maction`.** The child that is drawn has its boxes, and so has the element around it. What is drawn links to the child. Children that are not drawn have no boxes.

### What is linked

- **Glyphs** have the part of the element's `text` that they draw. A ligature has all its characters. A combining mark with a glyph of its own has its own, and one that is drawn with its letter as one glyph has both. A stretched operator has the operator's whole text, also where it is drawn in several pieces or with lines.
- **Rules and signs** have no text and lead to the element that they are part of: a fraction bar to the `mfrac`, a radical sign and its bar to the `msqrt` or `mroot`, lines and a frame to the `mtable`, strikes to the `menclose`, a carry's crossout to the `mscarry` or `mscarries`, a background to the element that has it.
- **An `mglyph`** has its image, and with `characters` the glyphs of its `alt`.
- **An element that breaks over rows** has a box in each. An operator that is repeated where a line breaks has a link in each row to the same text. A sign that is shown only there, for `linebreakmultchar`, leads to its `mo` without text.
- **What draws nothing** has a box where it takes a place in the layout, and no links: an `mphantom`, an `mspace`, and an `mpadded` with a size around an empty `mi`, which is a [blank](#blanks) if it has an `id`. What is inside an `mphantom` has no boxes. Neither has an empty `mrow`, `none`, or an operator of Content MathML that has no sign.

There are never more links than drawing commands with `elements`, and never more than glyphs and commands together with `characters`.

### Places in the markup

`MathSource` parses as `MathMLNode.parse` does, and keeps the places of the elements and of the characters beside the tree. A tree that an app builds, or one that it changes, has none.

- **An element of MathML** has its markup from the start tag through the end tag. One of LaTeX has what it was made from, such as `\frac{a}{b}` for an `mfrac`. An element that the parser adds, and nothing is written for, has an empty range where it belongs.
- **A character** has what is written for it. An entity, a character reference and a LaTeX command stand for their characters as a whole: any part of the text that `&lt;` or `\alpha` stands for has all of it.
- **Units** are those of the language, as the [contracts](#contracts) have them: UTF-16 code units in Swift, Kotlin and C#, and bytes of UTF-8 in C++. For a document that is not in UTF-8, places are in its decoded text. No place counts a byte order mark.
- **An error** has a place too, where the parser knows it: `MathSourceError` has the error that `MathMLNode.parse` throws and the `offset` of what is at fault.

| Binding | Parse | Element | Text | Error |
| --- | --- | --- | --- | --- |
| Swift | `MathSource(latex:)`, `MathSource(xml:)` | `range(ofElement:)` | `range(ofText:inElement:)` | `MathSourceError` |
| Kotlin | `MathSource.parseLatex`, `MathSource.parse` | `elementRange` | `textRange` | `MathSourceException` |
| C++ | `Source::parse_latex`, `Source::parse` | `element_range` | `text_range` | `SourceError` |
| C# | `MathSource.ParseLatex`, `MathSource.Parse` | `ElementRange` | `TextRange` | `MathSourceException` |
| C | `mml_node_parse_latex_with_source`, `mml_node_parse_with_source` | `mml_source_element` | `mml_source_text` | The `offset` that parsing returns |
| Rust | `latex::parse_with_source`, `mathml::parse_with_source` | `SourceMap::element` | `SourceMap::text` | `source::SourceError` |

## Table alignment groups

LTR and RTL table columns follow the side-width algorithm in [MathML 3, section 3.5.5](https://www.w3.org/TR/MathML3/chapter3.html#presm.maligngroup). Each `maligngroup` starts a group. Corresponding groups share the maximum widths on each side of their alignment point; missing trailing groups act as empty groups. Ungrouped cells use ordinary `columnalign`, and a wider heading shifts the complete aligned cells together.

Authored `columnwidth` and `width` and equal tracks allocate the grid after measuring shared group side widths. Wrapping then uses each cell's full allocated spanning interval, including internal gaps, and group alignment is resolved again from those fragments. Fixed column floors and shared unbreakable group widths both contribute to the reported feasible minimum; neither is clipped by a smaller host budget. The fully broken aligned fallback remains bounded by the existing cell-rebuild limits. Equal tracks do not combine groups across different spanning intervals or change mixed `alignmentscope` behavior. Overlapping labels add no main-grid gutter and consume their own marks independently, as ordinary labels do.

`groupalign` resolves from table, row, cell, then group. An enclosing `mstyle` supplies a table default, which an explicit table setting overrides. Table and row values are braced lists such as `{right left} {decimalpoint}`; cells use unbraced lists. Last values and last lists repeat. Explicit `malignmark` overrides automatic left, right, center, or decimal-point alignment. Only the first mark in source order applies. A mark addresses the immediate neighbor's edge; a missing neighbor contributes a zero-width edge at the mark.

The renderer uses glyph ink for ordinary element edges and advances for numeric digits, explicit spaces, text whitespace, and embedded token marks. Internal spacing within a group remains unchanged; a group's room also has the space around its elements, such as an operator's `lspace` and `rspace` and the space beside a letter's ink, so a table of one row is as wide with groups as without them. The [algorithm of §3.5.5.10](https://www.w3.org/TR/MathML3/chapter3.html#presm.malign) measures groups between their glyphs, which sets `x=1` with no space at all; the example at the start of §3.5.5 has the space. Decimal alignment uses the first number reachable on the group's baseline, its first inherited `decimalpoint` character, or the number's end when no decimal is present. With no reachable number, it uses the group's right edge. Numbers in scripts and fractions do not capture decimal alignment. Explicit marks may appear within these structures.

Groups can cross nested rows and styles, including redundant `dir="ltr"` declarations, and pass through phantoms, expanded fences, selected actions and semantics. Groups inside other layout schemata do not subdivide the outer cell. A nested table consumes marks in its own alignment scopes, including after forced or automatic cell wrapping. Its `alignmentscope="false"` columns instead expose their explicit marks to the enclosing scope. Boolean scope lists repeat their last value. Labeled-row labels do not participate in column alignment.

Embedded token marks preserve their raw UTF-16 position in the marker child's `MathMLNode.tokenTextOffset`. The XML parser sets this field without changing token text. A host building a tree may set the field directly; nil means the displayed token content's end, including glyphs appended by the host-marker convention and excluding a string's closing quote. Explicit positions are clamped to the raw text's bounds; positions inside a surrogate pair round down to that scalar's start. Positions are mapped through whitespace normalization, glyph fallback expansion, string quotes, and variant mapping. Inline images, legacy font glyphs, and decorated fallbacks contribute their rendered box advances. Undecorated fallbacks retain full-token shaping. Explicitly enlarged or stretched image operators scale their alignment points with their drawing. Mapping never resolves a glyph or lays out a prefix again.

### Wrapping and spans

Forced and automatic cell breaks retain alignment groups. A group that goes on over several lines has a part on each, and every part aligns by itself, as if its line were a cell of its own. The table has one place for each group, the same on every line and in every row:

- **Left, right and center.** Each part starts at the group's left edge, ends at its right edge or is centered in it. With `groupalign="{right left}"`, the operator that starts a continued line is under the relation of the first line.
- **Decimal point.** Each part aligns by its own first number. A part without one ends at the decimal point, as a group without one does.
- **An explicit `malignmark`.** The line that has the group's first mark aligns by it, whatever `groupalign` says. What the group has on the lines before ends at the mark's place, and what it has on the lines after starts there, so that a mark before a relation keeps the later lines under that relation. In a right-to-left table, the lines before end at the mark's place on their left, and the lines after start there on their right.

[MathML 3, section 3.5.5](https://www.w3.org/TR/MathML3/chapter3.html#presm.maligngroup) gives a group one alignment point and does not say what becomes of it when a line breaks. Taking the point from all the lines together would move them as one block, which leaves a continued line under no edge that a reader can see. Continuing at the mark, rather than by `groupalign`, keeps the lines with the thing that was marked.

A group's side widths are those of its widest part on any line. Lines no wider than a column can therefore need more than its width once their groups line up. So the grouped cells of a column, or of the same span of columns, all break to one shorter width where they must: the widest found at which they fit with the room they give each other. (A narrower one is used where it leaves more cells on one line and the column less tall.) A cell stays on one line where its groups, unbroken, fit in the room that the column's groups then have, so a short equation stays whole beside a long one that breaks. It may add up to 8% to that room: a whole row has the space that a break removes, and its brackets are larger beside a fraction, and a cell should not break for those alone. The cells beside it do not get more lines for that, unless the column has fewer in all. A cell that would fit alone can still break, when that leaves another cell the room it needs. Corresponding groups retain their source indices across lines. The first source mark still supplies the point, including a mark on a later line. Cell line breaks and baselines need not match those of another cell. Text marks follow their word through shaping; a mark in a trimmed separator belongs to the preceding word for `edge="right"`, or the following word otherwise. Paragraph-edge marks remain on the first or last word. When a separator remains on the line, its mark retains the original caret instead of snapping to a word edge. Row marks use the final bounds of their neighboring element. Where that element is itself broken across the cell's lines, a mark uses its part nearest to the mark: the first of an element that follows, the last of one that comes before. A mark that a break separates from its element belongs to that element's line. In a cell without groups, whose marks pass to the table around it, a mark uses the bounds of all the parts together. This applies to nested rows, reshaped or segmented text, and resized fences. Targets resolve after stacking the cell's lines and before nested table scopes consume or export their markers. Break-only spacers carry no content extent into their new line's group. A nested background around the whole of a group covers the group's room on every line; one around some of its elements is as wide as they are.

### Minimum width of grouped cells

The table measures a fully broken, aligned layout for its minimum width, and uses that layout where no wider lines fit.

The widest width at which a column's cells fit does not become narrower when the column gets more room, so a grouped cell normally takes no more lines in a wider table than in a narrower one. The search tries at most ten widths, so where a layout with fewer lines fits only within about 1% of one width, it can be missed. The number of lines can still grow with the width in these cases:

- Which cells of a column stay whole depends on the room each group has, and where the other cells break changes that. A cell can be whole at one width and take a line more at a slightly greater one, where the cells beside it take fewer.
- Content without groups can do so too: a break at a relation is preferred to a fuller line that ends at a sum, and at some widths takes a line more.
- A table with alignment groups inside a grouped cell of another table does not search for a width. Where breaking its cells to its columns overflows, it is fully broken.
- Column-spanning cells that overlap other spans only in part can make the columns wider together than each cell needs. The table is then fully broken.
- A formula that has taken a quarter of the work allowed for repeated layout or for text in lines stops searching, and keeps the best layout found.
- Where other content stands beside the table, the width left for the table depends on how that content breaks.

Negative spacing and height-dependent ink can make fragmentation wider; in that case the natural aligned layout remains available. A group's reserved sections still contribute to the column width even when its fragments occupy different lines, so an aligned table can have a larger minimum than its individual unbreakable units. The returned `widestUnbreakableWidth` is verified by laying the formula out again at that width.

Row-spanning cells participate in their column's ordinary group alignment. Column-spanning cells align with cells covering the same source-column interval (same starting column and `columnspan`); other overlapping intervals remain independent. Their shared width constrains the combined tracks and gaps, and `columnalign` places the complete aligned cell in that span. The inherited `groupalign` list comes from the starting source column. If every covered column has an alignment scope, the interval is a local scope. If every column has `alignmentscope="false"`, explicit marks pass to the enclosing scope. A span crossing a mixture of scoped and unscoped columns is atomic and consumes its internal markers.

MathML 3 leaves line-breaking and span interactions unspecified. These are the renderer's defined policies for those cases.

### Direction within alignment groups

Rows, inferred rows and table columns progress in their inherited direction. Source group indices and attribute lists retain source order: in an RTL table, the first column and first group section are rightmost, and missing trailing groups reserve space on the left. `left` and `right` remain physical edges; decimal numbers retain LTR digit order. Explicit row marks select the physical neighbor specified by `edge`, so that neighbor changes source side in RTL. Token marks retain their mapped positions within the token's shaped text or attachments. Labels remain on their authored physical `side`, outside the reflected main grid. Column and row rules, including interruptions for spans, use that grid's physical edges.

A nested row or style that changes effective direction forms an atomic extent in the enclosing group. Its internal marks, numbers and groups do not propagate; its advance, ink overhang and background do. A declaration that preserves direction retains groups. This rule applies in both directions. Such rows resolve their own line breaks before joining an outer paragraph. Ordinary RTL row breaks retain source order and place each line from right to left; glyphs and images retain their original drawing orientation. Indentation and column alignment continue to use physical left/right coordinates.

Scripts, radicals and other layout schemata follow the [direction rules](#directionality). Explicit marks move with their containing components, without reflecting the mark's local token coordinates or subdividing a schema into outer groups. Elementary grid columns retain MathML 3's explicit LTR policy.

Metadata visits only the laid-out tree and is retained inside cells. Group measurements and column side-width scans are linear in event count; restoring source priority for deferred children sorts marker events, bounded by the node limit. Drawing paths and background prefix ranges add a factor bounded by the existing depth limit. The ordinary bounds on nodes, text, stack, extent and layout retries continue to apply. No new unrestricted subtree search or layout retry is introduced. Grouped tables add one fully broken cell measurement within the existing cell-rebuild and text-work budgets. Span scope checks use prefix counts, so a wide span does not rescan its columns for each marker. Fragment reconstruction retains stable marker identities to restore source priority after deferred layout and cached-cell restamping. Neighbor targets follow the active heap cursor through nested rows; generated fragment edges charge the shared 2,000,000-unit text/assembly budget. Target references retain the pass counter, without retaining the layout engine, and resolved marks do not export their targets to another scope. Token offset mapping scans bounded source and resolved text; only the first mark is measured, using the existing per-line shape for wrapped text and one shaping line per original textual part.

## Directionality

`dir="rtl"` changes structural progression independently of token text. A valid `ltr` or `rtl` value is inherited; a descendant can override it, including directly on a schema. Invalid values preserve the inherited policy. The default structural direction is LTR. This follows [MathML 3 §3.1.5](https://www.w3.org/TR/MathML3/chapter3.html#presm.bidi): vertical shifts stay the same, and leading/trailing placement reverses. Components are placed individually; no complete formula or token bitmap is reflected.

| Elements | Direction policy |
| --- | --- |
| `math`, `mrow`, inferred rows, `mstyle` | Children progress in source order from the leading side: right in RTL. |
| `msub`, `msup`, `msubsup` | Postscripts attach on the left in RTL. Subscript depth, superscript height and pair gaps use the same MATH constants as LTR. |
| `mmultiscripts`, `mprescripts`, `none` | Postscripts go on the left, prescripts on the right in RTL. Each list keeps source progression order; prescripts progress toward the base and postscripts away from it. Empty slots retain the existing pair spacing. |
| `msqrt`, `mroot` | The surd goes on the right in RTL, its bar extends left over the radicand, and the degree sits in the gap at the sign's upper right. Only the generated surd outline is reflected, including MATH variants/assemblies and drawn fallbacks. Wrapped radicands align toward the sign. |
| `mfrac` | Stacked numerator and denominator remain vertically arranged. `numalign` and `denomalign` use physical left/right. A beveled numerator leads on the right in RTL, the denominator follows on the left, and the generated slash reverses its slope. In both directions, a slash that would cut through a part moves clear of it. A literal slash in `mo` retains Unicode's text policy. |
| `munder`, `mover`, `munderover` | Children inherit their own direction and remain vertically stacked, centered unless [`align`](#underscript-and-overscript-alignment) says otherwise; its `left` and `right` are physical sides. Centered accents use the actual glyph's physical attachment point; centered limits retain the actual glyph's slant correction. Inline movable limits use the script policy, attaching on the left in RTL. |
| `mpadded` | `lspace` is leading space: content's physical left edge is `width − lspace − content.width` in RTL. Relative/pseudo-unit dimensions and vertical offsets retain their existing meaning. |
| `menclose` | Surds, long-division curves and phasor angles move to the leading/right side in RTL, the angle mirrored; actuarial and madruwb vertical sides move to the trailing/left side. Only these directional decorations change. Explicit `left`/`right`, top/bottom, strikes, `updiagonalarrow` and `northeastarrow` remain physical. Combined notations retain each notation's policy. |
| `mfenced` | Fences and separators use ordinary row progression and token shaping. Stretched font glyphs and drawn fence fallbacks use the corresponding physical RTL fence. |
| `mphantom`, `merror`, `semantics`, `maction` | Content or the selected child inherits direction. Phantom geometry, symmetric error frames and selection policies retain their existing meaning. |
| `mtable`, `mtr`, `mlabeledtr`, `mtd` | Columns follow structural progression; source attribute lists keep source order. Alignment modes and label sides remain physical. See [alignment groups](#table-alignment-groups). |
| Elementary math | Grids, digits, carries' column order and division frames retain the explicit LTR policy, independently of surrounding direction. Carry/token contents still inherit text direction. See [elementary direction](#elementary-direction-and-columns). |

Each token is shaped separately, preserving Arabic joining, Hebrew ordering, combining marks and [Unicode mirroring](#mirrored-symbols). Numbers remain LTR. Latin letters, digits and host images keep their drawing orientation when their component moves. Local overrides can therefore put an LTR expression inside an RTL radical, or an RTL expression inside an LTR script base.

Script corner kerning samples the physical adjoining corners: an RTL postscript uses the base's left corners and the script's right corners. A glyph's right-side italic correction does not become a left overhang when that unchanged glyph acquires a left-side postscript. Accent attachment and limit slant are likewise font/glyph geometry, not reflected child coordinates; those of a [mirrored symbol](#mirrored-symbols) are mirrored with it. Compound/fallback/assembled boxes retain the documented zero-corner-kern policy. A script on the left of a base, whether an RTL postscript or an LTR prescript, moves away from it where their ink would meet. Bidi wrapping needs the whole paragraph's context, and script corners are physical, not logical.

Explicit alignment marks within a schema are translated with the child that owns them. Groups inside a schema do not subdivide the outer table cell; the explicit mark can still align the entire schema. Direction-changing rows/styles retain the existing atomic scope policy. Same-direction script bases can fragment in source order, holding scripts to the last base fragment; opposite-direction rows and locally overridden script structures resolve their internal breaks before joining the enclosing paragraph. Root `math` establishes the paragraph direction without prematurely stacking it. Existing ID-anchor scope limitations continue to apply.

Restrictions remain the same in both directions: script annotations and operator bases stay atomic, and unknown enclosure notations are ignored. Breakable under/over bases repeat their attached annotations; explicit padding resolves against each host-row fragment. Mixed image/text bidi tokens use logical paragraph ranges and per-line shaping, preserving local fallback backgrounds and image baseline placement. Direction does not add CSS layout, or glyph substitutions beyond the font's shaping and [mirrored symbols](#mirrored-symbols). See the [fragmentation policy](#line-breaking). The node, text/assembly work, extent, retry and stack limits remain in force. See [worker stack coverage](developer-guide.md#worker-stack-coverage) for the tests of deeply nested RTL formulas.

### Mirrored symbols

Unicode marks some characters as mirrored in right-to-left text, and [MathML 3 §3.1.5.2](https://www.w3.org/TR/MathML3/chapter3.html#presm.bidi) has each replaced by its counterpart or drawn as its mirror image:

- One with a counterpart in the font is drawn as that character: `(` as `)`, `∈` as `∋`, and `∕` (U+2215) as `⧵`.
- One without, such as `∑`, `∫`, `∂`, `∝` or `≠`, is drawn with the glyph the font has for right-to-left text (OpenType's `rtlm` feature), as [MathML Core](https://www.w3.org/TR/mathml-core/) asks. XITS Math and Noto Sans Math have such glyphs.
- Where the font has neither, as STIX Two Math and Latin Modern Math have no `rtlm` glyphs, the character's glyph is drawn reflected, at any size and however it is stretched. Core leaves this case open.

A mirrored integral leans the other way, so its limits lean with it, and a subscript on its left tucks in under it as one on the right does in a left-to-right formula. This applies to a token of one character; within longer text only the first two do.

Not every notation with Arabic letters mirrors these signs: formulas in Morocco and Iran often run left to right (MathML 3 §3.1.5), and there nothing is mirrored. Mirroring goes by the direction of the token, so `<mo dir="ltr">∑</mo>` keeps the sign unmirrored in a right-to-left formula. Characters that Unicode does not mark, such as `∏` and `/`, are never mirrored.

## Elementary direction and columns

MathML 3 makes elementary math an explicit exception to overall layout direction. [Section 3.6](https://www.w3.org/TR/MathML3/chapter3.html#presm.elemmath) requires columns, operators and carries to retain left-to-right order even in an RTL context. The same rules apply to `mlongdiv` by [section 3.6.2.1](https://www.w3.org/TR/MathML3/chapter3.html#presm.mlongdiv). Changing `dir` therefore does not reverse digits or mirror a completed stack image. Arabic and Hebrew text can appear inside its cells and carries.

| Feature | LTR and RTL elementary contexts |
| --- | --- |
| Digits and other row cells | Source order, from physical left to right. Each character of `mn` takes a column; other elements take one cell. |
| Logical column | Zero is the alignment reference; larger coordinates lie physically right. |
| `position` and `shift` | Positive values move towards the tens digit, physically left; negative values move right. Group shifts accumulate for every sibling, including rules. |
| `stackalign` | `left` and `right` mean physical sides; center uses the middle cell (right of the middle for even counts). |
| Decimal alignment | The separator occupies column zero before position offsets. An absent separator is implied after the first number, on its physical right. |
| `charalign` | `left`, `center`, `right` select the physical alignment within a column. |
| Carries | Associate with successive columns from left to right. Compass points retain physical north/east/south/west. |
| Crossouts | Strike the associated column's character; upward and downward diagonals retain their physical slope. |
| Rule overhang | `leftoverhang` extends physical left and `rightoverhang` extends physical right. |
| Spoken columns | Use these same coordinates and compass locations in either direction. Source text is spoken as written. |

`longdivstyle` controls physical operand and separator placement in either context:

| Style | Divisor | Result |
| --- | --- | --- |
| `lefttop` | Left | Above dividend |
| `righttop` | Right | Above dividend |
| `stackedrightright` | Right, above result | Right, below divisor |
| `mediumstackedrightright` / `mediumrightright` | Right, above result, shortened side rule | Right, below divisor |
| `shortstackedrightright` | Right, above result, divisor-height side rule | Right, below divisor |
| `stackedleftleft` | Left, above result | Left, below divisor |
| `stackedleftlinetop` | Left, underlined | Above dividend |
| `left/\right` | Left, followed by slash | Right, preceded by backslash |
| `left)(right` | Left, followed by closing parenthesis | Right, preceded by opening parenthesis |
| `:right=right` | Right, preceded by colon | Further right, preceded by equals |

Frame separators retain their specified shapes rather than adopting an operand's bidi direction. Operand contents retain their inherited token direction. The two stacked-left notations are among the Arabic-country conventions listed by MathML 3.

MathML 3 distinguishes overall schema direction from token base direction in [section 3.1.5](https://www.w3.org/TR/MathML3/chapter3.html#presm.bidi). In this engine, `dir="rtl"` and `dir="ltr"` inherit through `math`, `mstyle`, stacks, groups, rows and carries; a child's valid value overrides its parent's. The engine also accepts explicit direction on elementary containers to set their descendants' token direction. Invalid values, including the unsupported `auto`, inherit both text direction and layout direction. Shaped text uses the specified base direction with Unicode bidi processing, so a mixed token such as `<mtext>+ 12 אב</mtext>` can change internal visual order without changing its column. Numeric tokens retain LTR progression. With no explicit direction, the text's own sets it.

The supported scope is inherited bidi **token contents** and MathML 3's physical elementary column policy. Inside an elementary cell, rows, tables, scripts and radicals follow the inherited [layout direction](#directionality). The enclosing elementary columns progress left to right.

## Fonts

For the best spacing and stretchy operators, use a font with an OpenType MATH table. iOS and macOS both install STIX Two Math. In Swift, `MathStyle.fontName` selects another installed MATH font by PostScript name. After an app has registered or unregistered a font with CoreText, call `MathLayout.emptyFontCache()`, so that a name which was laid out with before is looked up again. A font without a MATH table still lays out, with built-in constants and drawn stretchy operators.
See the [math font comparison](math-font-comparison.md) for side-by-side examples and font selection on each platform.

### Arabic mathematical letters

`mathvariant` values `initial`, `tailed`, `looped`, `stretched` and `double-struck` draw an Arabic letter with the Arabic Mathematical Alphabetic Symbols (U+1EE00 to U+1EEFF). STIX Two Math and Latin Modern Math do not have these letters, and neither does any font that macOS 27 comes with. Without a font that has them, the letter is drawn as it is written. These two fonts have all 143 characters of the block and a MATH table, both under the SIL Open Font License 1.1:

| Font | PostScript name | Style |
| --- | --- | --- |
| [Noto Sans Math](https://github.com/notofonts/math) 3.000 | `NotoSansMath-Regular` | Sans-serif. It has the plain letters too, without the forms that join them. |
| [Katib Math](https://ctan.org/pkg/katibmath) 1.000 | `KatibMath-Regular` | Naskh letters with Latin letters and signs like those of STIX. It joins words. |

Supply the font with the app:

- **Apple platforms.** Register the font file before the first formula is laid out, with `UIAppFonts` in `Info.plist` or with `CTFontManagerRegisterFontsForURL`, and set `MathStyle.fontName` to its PostScript name. With another math font in the style, CoreText falls back to the registered font for these letters alone. CoreText remembers that no font has a letter, so a font registered later can go unused until the app starts again.
- **Android.** Put the file in the app's assets and give the style the `Font` made from it, as [Android fonts](#android-fonts) shows. Android falls back only to the system's own fonts.
- **Windows.** Name the file in `font_file` or `FontFile`, or an installed font in `font_name` or `FontName`. DirectWrite's fallback does not look through every installed font, so make the font the style's.
- **Rust.** Load the file as a `font::Face` and make it the `FontStack`'s first face, or add it with `with_face` to use it for the letters alone. `font::SystemFonts` finds either font when it is installed.

The letters of a word such as `جتا` or `نها` join. Where the math font has Arabic letters and no joining forms, as Noto Sans Math has, a word of two or more letters is drawn with the next font that joins it, and a letter by itself keeps the math font's glyph.

### Kerning of scripts

For single-glyph bases and scripts, MathKernInfo supplies height-dependent corner spacing after vertical placement. Both glyphs contribute, at their own sizes; negative values tuck scripts closer. A letter that is alone in an `mrow`, an `mstyle` or several of them is kerned as the letter without them, with the glyph and the size that an `mstyle` gives it. Compound expressions and fallback-font glyphs retain zero corner kerning.

### Fonts named in markup

`font-family` in a [`style` attribute](#css-in-a-style-attribute) and MathML's deprecated `fontfamily` name the font of the text in `mi`, `mn`, `mo`, `mtext` and `ms`. On an `mstyle` or another element around tokens, the tokens inherit it. Both take one name or a CSS list, of which the first installed font counts. A font is found by [the same rule](#how-a-named-font-is-found) on every platform.

```xml
<math><mn>12</mn><mo>+</mo><mn fontfamily="Courier">12</mn></math>
```

- **Missing fonts.** Where no font of the list is installed, the math font draws the text, as without the list. A formula can therefore look different from one device to the next. No font is downloaded.
- **Weight and slant.** The font is asked for its bold or italic face where the text is bold or italic, as an `mi` of one letter is. A font without that face draws the text with the face it has. An `mo` without letters, such as `+`, stays upright. An `mi` that leans past its advance takes the room it leans into, which stands in for the italic correction that text fonts lack.
- **What stays in the math font.** Characters that the font lacks do, and any `mathvariant` that is an alphabet of its own, such as `fraktur` or `double-struck`. So do operators that stretch, large operators and accents, because their larger sizes are in the math font's MATH table. All measures, such as the place of scripts and the thickness of a fraction bar, are the math font's too.
- **Generic families.** `sans-serif` and `monospace` are drawn with the math font's own sans-serif and monospace letters and digits, as the variants of those names are. They match the size and weight of the rest of the formula and are the same on every device, which a system's sans-serif font is not. Characters without such a form, such as accented letters, are drawn in the math font's usual style. `serif` and `math` are the math font. Other generic families are passed over.

An element's `font-family` overrides its `fontfamily`. At most 16 names of a list are read, and one formula can ask for 64 fonts by name, counting each style of a name and those of its `mglyph`s. A name past those is that of a missing font. `fontfamily` on an `mglyph` names the font of its `index` alone, and an `mglyph` does not inherit one.

#### How a named font is found

1. **The name.** It must match the whole of a name in the font's own file, in upper or lower case, in any language that the file has it in. It is looked for as a PostScript name (`Arial-BoldMT`), then as a full name (`Arial Bold`), then as a family's (`Arial`).
2. **The face that it stands for.** A PostScript or full name is one face. A family's name is its face of normal width that is upright and of weight 400, or the nearest to that, in this order.
3. **Bold and italic.** Bold or italic text takes the face of the same family that has the style, whichever kind of name was given. It is as wide as the named face and keeps a style that the named face has: italic asked of `Arial-BoldMT` is Arial Bold Italic. A face is bold from weight 600. Bold takes the one nearest to 700, and the lighter of two as near, and italic keeps the weight of the named face. If no face of the family has every style, the named face is used. A variable font has the weights and the italic that its axes give. The font lookup makes no face bold or slanted by itself.

The math font of the formula answers to its own names too, before an installed font does, unless bold or italic is asked for. A document that names a font looks the same only where that font is installed. Which fonts are, and whether two systems have the same version of one, is outside the rule.

### MATH value adjustments

MATH MathValueRecords include signed font-unit values and optional adjustment references. The reader applies supported VariationIndex records using the selected font's GDEF 1.3 ItemVariationStore. `MathStyle.fontVariations` supplies OpenType axis tags and user-coordinate values; CoreText selects the instance. The reader uses that instance's actual coordinates, normalizes them in `fvar` axis order and applies `avar` 1.0 mappings before interpolating deltas. Default instances are evaluated too. Unsupported axes have no effect on the selected font. For example, the `wght` tag is `0x77676874`:

```swift
let style = MathStyle(fontSize: 20, color: color, fontName: "MyVariableMathFont",
                      fontVariations: [0x77676874: 650])
```

Device corrections are ignored by default, preserving resolution-independent geometry. Opt into them with `MathStyle.mathDeviceScale`: a fixed number of output pixels per point, from 1/64 through 64. At an inherited font size of 10 points and scale 2, the reader selects 20 PPEM. PPEM rounds to the nearest integer (half values round up); corrections outside the record's inclusive size range are zero. A correction of -2 pixels at scale 2 subtracts 1 point, regardless of font units per em. Scripts and `mathsize` use their actual sizes. Invalid scales act as nil. Rebuild a layout to choose another scale; drawing an existing layout into any context keeps its measured positions, bounds and axis height unchanged. This policy adjusts MATH metrics, without enabling glyph-outline grid fitting.

The same policy applies to constants, glyph italic corrections, accent attachments, MathKern correction heights and values, and assembly italic corrections. Variation deltas are design units; Device deltas are device pixels. Integer fields without a MathValueRecord (such as script percentages and connector overlap) have no adjustment reference. Missing, unsupported, out-of-range or truncated adjustment data retains the unadjusted value. Kern heights must remain strictly ordered; invalid corrected ordering retains the original ordered boundaries. The usual extent bounds still apply.

Supported Device formats are signed packed 2-, 4- and 8-bit records. Variation support is limited to GDEF 1.3 stores with normal signed 16-/8-bit delta rows and `fvar`/`avar` 1.0; `avar` 2.0 and LONG_WORDS records are ignored. Malformed normalization data disables variation adjustments. Parsing bounds include 64 axes, 4096 regions/data subtables, 65,536 referenced region indices and 1,000,000 delta cells/rows. Font instances, resolved variation deltas and raw records are immutable; size caches use locks and fixed entry limits. Device-corrected kerning evaluates at most 1024 heights per corner table, retaining four exact-size results; larger tables keep selected-instance variation corrections and omit Device corrections.

The formats and units follow the primary OpenType specifications for [MATH](https://learn.microsoft.com/en-us/typography/opentype/spec/math), [Device and VariationIndex](https://learn.microsoft.com/en-us/typography/opentype/spec/chapter2#device-and-variationindex-tables), [variation stores](https://learn.microsoft.com/en-us/typography/opentype/spec/otvarcommonformats) and [coordinate normalization](https://learn.microsoft.com/en-us/typography/opentype/spec/otvaroverview). Font metrics are in font design units and image metrics are not, so the two are never mixed without an explicit conversion.

## Images

The host supplies the image named by an `mglyph` element's `src` attribute. See [Images.swift](examples/Images.swift) for the complete Swift example.

- The image is sized by the `mglyph`'s `width`, `height` and `valign`, sitting on the baseline unless raised or lowered. It may stand in any token, among its text, or alone in a row.
- `MathImageProvider { source in images[source] }` keeps the original one-pixel-per-point sizing. Use `MathImageProvider.resolving` to return a `MathImage` with intrinsic sizing metadata:

  ```swift
  let provider = MathImageProvider.resolving { source in
      images[source].map { MathImage($0, scale: 2) }
  }
  ```

  A 40-by-20-pixel image at scale 2 occupies 20-by-10 points. Alternatively, `MathImage(image, logicalSize: CGSize(width: 12, height: 18))` specifies its intrinsic size directly, including an aspect ratio different from the pixels.
- `MathImage` also accepts optional renderer-specific source metadata:

  ```swift
  MathImage(image, scale: 2, stretchDirection: .horizontal,
            italicCorrection: 3, topAccentAttachment: 8)
  ```

  The direction is a hint for a single-image `mo`, with markup and actual operator text taking precedence. It requires the `mo`'s explicit `stretchy="true"`; see [Image operators](#image-operators). Attachment values are **intrinsic logical points**, after interpreting `scale` or `logicalSize`, never pixels or em units. Italic correction is physical right-side script clearance, added to image advance; top-accent attachment is x from its physical left edge. Each must be finite and between zero and the sanitized intrinsic logical width, inclusive. An invalid value is ignored independently, keeping the image and other valid metadata. Dimension fallback happens before validating these bounds.
- Metrics scale by rendered-image width divided by intrinsic logical width. Authored height changes and `valign` shifts do not alter x metrics; aspect-preserving width changes, display enlargement and horizontal affine stretching do. RTL placement retains physical x coordinates and right-side clearance. The image and clearance scale down together if their combined advance would exceed the normal extent bound. Source metrics become whole-token metrics only when the complete displayed token content is exactly one resolved image. Mixed text/image tokens and multiple images use zero whole-token correction and the geometric accent center; a source coordinate does not describe an arbitrary compound token. Each source's advance still includes its supplied clearance when composing a mixed token. Missing-image fallbacks receive no image metadata; ordinary fallback text retains its existing font-metric behavior. No image metrics are inferred from pixels, text or `alt`, and no font glyph metrics or corner kerning are fabricated for an image. Font metrics are in design units and image metrics are in logical points, so they are never mixed.
- Explicit `width` and `height` take precedence over the intrinsic size. With one dimension, the other preserves the **logical** aspect ratio. Percentages and unitless multiples refer to the logical size: `width="50%"` halves both dimensions, while two explicit dimensions can stretch the image. Neither scale nor logical size changes `valign` or shrinks an unsized image in a script. Images remain subject to the normal extent bound and are scaled down together when needed.
- A scale that is zero, negative, or nonfinite falls back to pixel dimensions. The same holds if division by the scale produces a nonpositive or nonfinite dimension, or if either explicit logical dimension is nonpositive or nonfinite. Invalid metadata keeps the image available; it does not trigger `alt` text. Both provider forms resolve each distinct `src` at most once per formula, including missing images.
- Inside an `mn` in `mstack` or the working rows of `mlongdiv`, each image occupies one numeric column between the surrounding characters. The column grows to its width, just as it does for a digit, and uses the stack's alignment, spacing and carry placement. With no image, the entire fallback occupies that same single column, even when it has several characters or contains a decimal separator.
- With no provider, or when it returns nil, the `alt` text is drawn in its place, or U+25AF when there is none. Nothing throws.
- `src` reaches the provider as written. It is as untrusted as the rest of the markup: resolve it against the document yourself, and refuse what the document may not load.
- In a `MathMLNode` you build yourself, mark each `mglyph`'s place in its token's `text` with U+FFFC and keep the element, with its attributes, among the token's `children`. `MathMLNode.parse(xml:)` does this.

### Legacy mglyph fonts

An `mglyph` without `src` can name an installed font and a character in it, as MathML 2 has it: `<mglyph fontfamily="Arial" index="99" alt="c"/>`. `index` is a decimal character code, not the number of a glyph. `fontfamily` is one font's name here, not a CSS list or a generic family such as `serif`, and a pair of quotation marks around it is ignored. The font is found by [the rule for text](#how-a-named-font-is-found), in the bold or italic face that the `mathvariant` of the token asks for, its own or inherited.

`alt` is drawn when no installed font has the name, when the face has no glyph for the character, and in a `mathvariant` other than `normal`, `bold`, `italic` and `bold-italic`. No other font takes its place.

### Image operators

Math Motif preserves an `mo` containing `mglyph` at its author-sized dimensions and baseline by default, in inline and display math. This includes text beside the image. `width`, `height` and `valign` first establish each image's geometry according to [MathML 3 §3.2.1.2.2](https://www.w3.org/TR/MathML3/chapter3.html#presm.mglyph). Dictionary defaults continue to supply spacing, fences, accents and limit behavior, but do not scale or reposition image tokens.

An explicit `stretchy="true"` on the `mo` opts into Math Motif's affine geometry extension. [MathML 3 §3.2.5.8](https://www.w3.org/TR/MathML3/chapter3.html#presm.mo.stretch) leaves reasonable stretch directions to the renderer. The renderer-specific `imagestretchdirection="horizontal"` or `"vertical"` attribute on the core `mo` chooses the whole token's axis. Invalid values are ignored. This renderer-specific attribute is not inherited from `mstyle` or a wrapper; put it on the `mo`. Without it, actual operator text determines direction: a recognized horizontal arrow/accent character stretches horizontally; other nonempty text stretches vertically. An image-only token with exactly one `mglyph` can instead use its host-supplied `MathImage.stretchDirection`. Without a hint, or with multiple image children, the direction is vertical. `alt` does not name an operator or choose a direction. Direction never enables geometry by itself: the core `mo` still needs explicit `stretchy="true"`, and display enlargement still needs explicit `largeop="true"`. `stretchy` and `largeop` may also come from [`mstyle` or `math`](#defaults-from-mstyle-and-math); inherited `displaystyle`, `mathsize` and script style control layout normally.

For an image-only labeled arrow, no visible operator text is necessary:

```xml
<mover>
  <mo stretchy="true" imagestretchdirection="horizontal"><mglyph src="arrow" alt="maps to"/></mo>
  <mtext>label</mtext>
</mover>
```

The complete token stretches along that axis, including every image, surrounding text and image background. Vertical stretching covers sibling height/depth exactly; `symmetric` uses the resolved operator property and centers about the math axis. `symmetric="false"` uses the siblings' vertical center instead. With no siblings the center is the math axis. Horizontal stretching retains the token baseline. The default minimum is the complete author's token size; `minsize` and `maxsize` resolve relative values against that size, before any display enlargement. Explicit bounds can shrink the token below its author size when `minsize` allows it. A negative minimum is zero, and minimum wins when bounds conflict. Output remains subject to layout bounds. If a subnormal intrinsic size would require a nonfinite affine factor, its author-sized geometry is retained rather than creating nonfinite coordinates.

An explicit `largeop="true"` opts into display enlargement: the whole token scales uniformly to at least √2 times its author height and the font's DisplayOperatorMinHeight, then centers on the math axis. Inline math retains author sizing. When both opt-ins are present, display enlargement happens first; stretching and its min/max constraints then determine the final stretched axis, and vertical stretch positioning supersedes display centering and image `valign`. These are image-specific extension rules inspired by the font-operator metrics in [MathML Core §3.2.4.3](https://www.w3.org/TR/mathml-core/#layout-of-operators); Core does not define `mglyph` layout. They do not require image assets to supply OpenType MATH data.

`stretchy="false"` disables stretching, including min/max and symmetric effects; `largeop="false"` disables display enlargement and its centering. These switches are independent. Neither dictionary `largeop` nor dictionary `stretchy` alone changes an image token's geometry. The same opt-in policy applies to every `mglyph` child, including deprecated `fontfamily`/`index` forms and children falling back to `alt`; resolution does not change attribute semantics. This extension is renderer-specific: other MathML implementations may retain author dimensions, scale differently, or ignore image operator geometry. Authors requiring portable exact dimensions should use explicit false attributes.

No image is treated as a font construction. Optional host-supplied `MathImage.italicCorrection` and `topAccentAttachment` provide genuine source metrics in intrinsic logical points; see [Images](#images) for bounds and composition rules. A token consisting of exactly one resolved image preserves those metrics. They scale along x through authored image sizing, uniform display enlargement and whole-token affine stretching; vertical scaling and baseline shifts do not alter horizontal coordinates. Eligible scripts use italic clearance, limits use half the correction on each side, and accents align the physical attachment coordinates. RTL changes placement without mirroring the image, its physical right clearance or its attachment coordinate. Mixed text/image and multiple-image tokens have no whole-token attachment metrics: limits and accents retain geometric placement. Neither pixels, neighboring text nor `alt` supplies inferred metrics. In elementary-math numbers, each resolved `mglyph` or its fallback occupies one numeric column; see [Images](#images).

## Spoken readings

See [Speech.swift](examples/Speech.swift) for the complete Swift example.

`accessibilityDescription(locale:)` reads a formula in English, French, German, Spanish or Italian (`MathReading.languages`). It also selects the narrow British English `en-GB` variant; `MathReading.supportedLocales` lists the built-in voice tags. Selection tries the exact supported language/script/region/variant tag, then its base language, then a whole English reading. `MathReading.language` reports the selected tag, so the host's voice can match the words. For example, `en-GB` selects British bracket names, `fr-CA` selects `fr`, and `ja-JP` selects `en`. No unsupported regional sibling is guessed. Base-language requests keep their existing readings. `accessibilityDescription` is the English reading. Stacks and long divisions are read row by row with logical column positions, and an `mglyph` by its author-supplied `alt`. Embedded glyph descriptions follow token source order. Text and glyph descriptions are not translated, even when an `alt` looks like a known symbol or digit; symbol names and squared/cubed shortcuts apply to authored token text.

### Incomplete readings

A reading is bounded as layout is, but a formula past a [bound](#bounds) is read as far as the bound. `MathReading.exceededLimit` then names the bound, the first that was met, and it is `nil` for a reading of the whole formula. In C++ it is `Reading::exceeded_limit`, and in C the last parameter of `mml_node_read`. A program can say that the formula goes on, or read the `alttext` instead. Bounds that only layout has, such as those on width and on the work for tables, do not apply to a reading.

A reading that stops for an exception of a host's vocabulary is not an incomplete one: see [where a vocabulary runs](#where-a-vocabulary-runs).

### Blanks in a reading

A [blank](#blanks) is read as "blank", or as the word of the vocabulary for an empty cell: its `blank` term. An app can say something else for it by its `id`, such as what the learner has filled in:

| Binding | Words for blanks |
| --- | --- |
| Swift | `formula.accessibilityDescription(locale: locale, blanks: ["addend": "first answer"])` |
| Kotlin | `formula.accessibilityDescription(locale, blanks = mapOf("addend" to "first answer"))` |
| C++ | `read(formula, "en", VocabularyCatalog::standard(), {{"addend", "first answer"}})` |
| C# | `formula.GetAccessibilityDescription(culture, blanks: words)` |
| C | `mml_node_read_with_blanks` with an `MMLBlank` for each |
| Rust | `speech::read_with_blanks` |

The words are read as they are, in place of the blank, and are not translated. A blank without words, or with empty ones, is read as the vocabulary's term. The words count toward the bound on a formula's text.

### Adding vocabularies and regional overrides

An immutable `MathVocabularyCatalog(vocabularies:)` adds complete language providers or explicit regional overrides for a call to `accessibilityDescription(locale:vocabularies:)`. Providers implement `MathVocabulary`; `MathRegionalVocabulary` explicitly forwards complete vocabulary and compositions to its `Base`, with selective overrides. See [Custom vocabularies](#custom-vocabularies) for the required terminology, composition hooks and matching rules.

### Structural readings

Side limits on a large operator (`msubsup`, including a single operator selected through `semantics` or `maction`) use the same from/to wording as `munderover`. Ordinary bases retain subscript/power wording, with an ending for compound powers. An explicit `largeop="false"` disables the limit interpretation.

Recognized under-accents name the accent and its position. Bars below a base use the underbar name; a lower brace uses the underbrace name. An explicit `accent="false"` or `accentunder="false"` preserves the ordinary over/under reading. Combined under/over accents are read lower first, then upper. Prime sequences, whether repeated ASCII/Unicode primes or double/triple/quadruple-prime characters, announce each prime within the source-text budget. Mixed strings retain ordinary exponent wording.

A prime is said with its base and is no power. It comes before a subscript, and whatever else is over the base comes last:

| LaTeX | English reading |
| --- | --- |
| `f_1'` | f prime sub 1 |
| `f_1''` | f prime prime sub 1 |
| `f'^2` | f prime squared |
| `f_1'^2` | f prime sub 1 to the power of 2 |
| `\sum_i'^n` | the sum prime from i to n |

This holds for `msup`, `msubsup`, an `msup` around an `msub`, and an operator with limits over and under it. In `mmultiscripts` each script is read at its corner.

The accents of every [LaTeX accent command](#latex-input) have names. `\overrightarrow{AB}` is read as `\vec` is, "A B vector", and `\overleftarrow{AB}` is "A B with left arrow above".

Some characters are read by where they are. "∥" is "parallel to" between two operands where it is the only one of its row, or as a script alone, and a double vertical bar otherwise. "⊥" is "perpendicular to" between two operands or as a script alone, and "bottom" otherwise. A `form` of `prefix` or `postfix`, or `fence="true"`, says that either is not a relation. "∘" or "°" over a number is degrees: `90^\circ` is "90 degrees".

A symbol without a name is read as it is written, and what is then heard depends on the voice. The [wording audit](speech-wording-audit.md#further-symbols-and-accents) lists the names of symbols and accents in each language.

`mfenced` reads its configured separators: whitespace is ignored, an empty list inserts nothing, and the last separator repeats when there are more gaps than separators. Known mathematical symbols in `mi`, including infinity, receive the same localized name as in `mo`. `mtext`, `ms`, unknown identifiers, and image `alt` retain author wording.

Square and cube roots retain their special names. Indices 1 and 4–10 use source-backed ordinal forms in all five languages. The conventional variable `n` uses an ordinal in English, French, German and Italian; Spanish uses `raíz de índice n de x fin de raíz`. Spanish numeric roots follow MathCAT's ordinal-first order, for example `cuarta raíz de x`. Other numeric or compound indices use an explicit index phrase. French root and limit templates elide `de` before a written vowel (`d'a`); they do not infer silent/aspirated `h`, unwritten letter pronunciations, or the language of author text. The disjunctive words `oui`, `onze` and `onzième` retain `de`. The choice to elide before vowel-letter variables is a deterministic speech policy; letter-name usage and regional naturalness still need human validation; see [Remaining human review](speech-wording-audit.md#remaining-human-review).

### Labels, binomials and strikes

| Formula | English reading |
| --- | --- |
| `a=b\tag{1}` | a equals b , label 1 |
| `\begin{align*}a&=b\tag{1}\\c&=d\end{align*}` | line 1: a equals b , label 1 line 2: c equals d |
| `\binom{n}{k}` | n choose k |
| `\binom{n+1}{k}` | binomial n plus 1 over k end binomial |
| `\binom{n}{k}^2` | binomial n over k end binomial squared |
| An `mfrac` with `linethickness="0"` | n above k |
| The same with n + 1 above | start stack n plus 1 above k end stack |
| `\cancel{x}` | crossed out x |
| `\cancel{x+1}` | crossed out x plus 1 end crossout |

**Labels.** A table with an `mlabeledtr` is read as equations and not as a table. Each row is a numbered line, unless there is only one, and its label comes after it. The parentheses around a whole label are not said. A cell that begins with an operator between two operands goes on with the cell before it, and any other cell follows a comma. [Aligned equations](#equations-cases-boxes-and-what-is-over-a-base) without a label are read in the same way.

**Binomials and stacks.** An `mfrac` whose `linethickness` is zero is a binomial coefficient where "(" and ")" are directly around it, as operators or as the fences of an `mfenced`. The parentheses are then not said. Anywhere else, in brackets for example, one part is above the other. The markup does not say what a stack in parentheses means, so a column vector or a Legendre symbol that is written that way is read as a binomial coefficient too: give such a formula an `alttext`.

**Strikes.** An `menclose` whose `notation` has a diagonal, vertical or horizontal strike is crossed out, whichever strikes it has and however many. A [box](#equations-cases-boxes-and-what-is-over-a-base) is said too, and its other notations are not. The arrow `updiagonalarrow` is no strike.

The short form has no ending, so it is used only where both parts, or the struck content, are single tokens. It is not used for a base with a script, a numerator, or a part of another binomial or stack: what follows would be heard as part of it.

The [wording audit](speech-wording-audit.md#labels-binomials-and-strikes) has the readings in the other languages.

### Equations, cases, boxes and what is over a base

| LaTeX | English reading |
| --- | --- |
| `\begin{aligned}a&=b\\c&=d\end{aligned}` | line 1: a equals b line 2: c equals d |
| `\begin{cases}x&x>0\\0&\text{otherwise}\end{cases}` | 2 cases case 1: x , x is greater than 0 case 2: 0 , otherwise |
| `\sum_{\substack{i<n\\j<n}}a` | the sum under conditions i is less than n , j is less than n end conditions a |
| `\boxed{x}` | boxed x |
| `\boxed{x+1}` | boxed x plus 1 end box |
| `\overset{!}{=}` | equals with exclamation mark above |
| `\xrightarrow[g]{f}` | goes to with g below with f above |
| `\overbrace{a+b}^{n}` | quantity a plus b end quantity top brace with n above |

**Equations.** MathML has no element for equations, so a table without a label is read as equations only where its attributes are those of aligned ones: `aligned`, `align*`, `split`, `gathered`, `gather*` and similar markup. That is one of these, without rules or a frame:

- columns aligned `right left`, in pairs, with a `columnspacing` of zero inside the first pair, and `displaystyle="true"` on the table or on an `mstyle` in its cells
- one column, with `displaystyle="true"` on the table and a relation such as "=" in a cell

Any other table is read by its rows. A table that does not say it is equations stays a table, because the same markup may be a matrix or a table of data.

**Cases.** A table after a "{" that is not closed is cases if it has one or two columns, all aligned `left`, without rules, and its second column does not begin with an operator between two operands. In one column, or where the second begins with such an operator, it is a system of equations if it has a relation: the brace is said, and then the lines. The brace of cases is not said. "end cases" comes only where something follows them.

**Conditions.** A table of one column and more than one row, in the lower script of an operator that takes limits, such as "∑" or "max", is a list of conditions. This is what `\substack` makes.

**Boxes.** An `menclose` whose `notation` has `box` or `roundedbox` is boxed. As with a strike, the short form is for a single token with nothing after it that could be heard as inside. With a strike as well, the box is said first: "boxed crossed out x".

**Over and under.** A script over or under a base is "with … above" or "with … below", unless it is an accent with a name or the base takes limits. A base of more than one part is a "quantity", with an end. An operator that takes limits is read "from … to …" and "the sum under …", and with an upper limit alone "the sum with n above". An "!" that is a whole script is an exclamation mark, not a factorial.

The [wording audit](speech-wording-audit.md#equations-cases-boxes-and-what-is-over-a-base) has the readings in the other languages.

### Elementary math and columns

Every stack announces its alignment and the column of each cell. Column zero is the alignment reference, and column numbers increase to the right. Negative columns lie to its left. For decimal alignment, the decimal separator (or the implied separator after the first number) occupies column zero before position offsets. Right alignment uses the boundary after the last cell as its reference. Center alignment uses the middle cell, or the cell to the right of the middle for an even count. These are the same logical coordinates used by drawing, independent of font or physical widths. Elementary columns always progress left to right under MathML 3, including within `dir="rtl"`; their speech coordinates and compass locations retain the same convention in both directions. See [elementary direction](#elementary-direction-and-columns).

`position` and every group's incremental `shift` accumulate, including shifts past lines and nested groups. Numbers directly in a stack row are spelled digit by digit, naming point, comma and grouping space literally; punctuation is not guessed to be a decimal or grouping separator. `mstyle` is transparent to the grid, `none` names a blank column, and a compound formula occupies one cell. Each embedded `mglyph` in a number also occupies one cell, speaking its entire author `alt` literally for resolved images, legacy font glyphs and fallbacks. Its `alt` supplies neither digit columns nor a decimal separator; an absent or empty `alt` is silent but still reserves the column. Numeric divisor/carry operands likewise keep glyph descriptions whole. Decimal-point settings inherited from `math`/`mstyle` and changes within row styles determine the alignment. A finite line names its first and last columns, including a one-column line; zero length names the whole stack width.

Carries name their columns and compass locations. A child's valid location overrides the row location; an invalid location uses the row's. The crossout target is the annotated column’s digit, irrespective of the carry’s compass location. Crossouts name all recognized drawn strike styles in a fixed order: upward diagonal, downward diagonal, vertical, horizontal. An explicit child crossout overrides the row, including `none`. A `none` slot has neither a location nor a crossout. The introduction says **carries or borrows** because MathML uses `mscarries` for both and does not encode which operation the annotation represents. No subtraction heuristic guesses that a particular annotation is a borrow.

Long division describes the divisor/result positions and its frame, distinguishing all ten supported `longdivstyle` values. Unknown values use the drawing default; the specification's `mediumrightright` alias is accepted. Divisor, dividend and result keep their explicit labels, then working rows follow. Standalone numeric divisor tokens and results placed beside the dividend are spelled digit by digit. A result drawn above the dividend names its shared columns; grouped operand rows retain their own positions and shifts.

Speech observes the [source limits](#bounds). Generated line endpoints use constant space even for extreme `length` attributes; omitted content is not recovered by an accent, prime, squared-power or root shortcut. Logical coordinates describe presentation, not inferred arithmetic meaning. Spatial wording is composed for this engine and has not been certified by native speakers or assistive-technology users.

### Multiscripts

`mmultiscripts` reads the base first, then the right script pairs, then the left script pairs after `mprescripts`. Pairs follow source order: in the left-to-right layout, right pairs go from nearest to farthest from the base, while left pairs go from farthest to nearest. Each pair reads its subscript before its superscript. Every nonempty script names its side and kind. A `none` is silent but still occupies its slot, and an empty pair is silent. Compound scripts include a closing phrase; single tokens, including those selected through `semantics` or `maction`, do not.

For example:

```xml
<math>
  <mmultiscripts>
    <mi>C</mi><mi>k</mi><none/>
    <mprescripts/><mi>n</mi><none/>
  </mmultiscripts>
</math>
```

The English reading is `C right subscript k left subscript n`.

| Language | Right subscript | Right superscript | Left subscript | Left superscript |
| --- | --- | --- | --- | --- |
| English | right subscript | right superscript | left subscript | left superscript |
| French | indice droite | exposant droite | indice gauche | exposant gauche |
| German | rechter unterer Index | rechter oberer Index | linker unterer Index | linker oberer Index |
| Spanish | subíndice derecho | superíndice derecho | subíndice izquierdo | superíndice izquierdo |
| Italian | pedice destro | apice destro | pedice sinistro | apice sinistro |

Compound scripts close with `end subscript` / `end superscript` (en), `fin d'indice` / `fin d'exposant` (fr), `Ende Index` (de), `fin de subíndice` / `fin de superíndice` (es), or `fine pedice` / `fine apice` (it). For example, a right subscript containing `n + 1` reads `right subscript n plus 1 end subscript`. Nested multiscripts close before the next outer script. The order is the same in every supported language and fallback. For incomplete, nonconforming pairs, speech reads the available slot; every `mprescripts`, including a repeated marker, resets to a left subscript slot.

For the sources of individual terms and examples that still need native-speaker review, see the [speech wording audit](speech-wording-audit.md#remaining-human-review).

## Custom vocabularies

`MathVocabularyCatalog` selects a provider once before the bounded speech traversal. Its `languages` are the actual selectable BCP 47 voice tags. Custom providers precede built-ins; the first complete provider for a canonical tag wins. Catalogs are immutable values supplied per call; registration has no global state. Providers must use stable, thread-safe terminology and pure composition functions. Spoken localization must preserve authored content and the actual language.

```swift
let catalog = MathVocabularyCatalog(vocabularies: [MyVocabulary.self, MyRegionalVocabulary.self])
let reading = formula.accessibilityDescription(locale: requestedLocale, vocabularies: catalog)
// Select a host voice with reading.language, which can differ from requestedLocale.
```

### Matching and fallback

Tags support a language, optional script, optional region, and standard BCP 47 variant subtags. Underscores and casing are normalized (`QAA_zz` becomes `qaa-ZZ`), without adding likely subtags. For a requested locale, Unicode/private extensions and ICU keywords are ignored for vocabulary matching: `en-GB-u-nu-latn` and `en_GB@calendar=gregorian` select `en-GB`.

Selection tries the exact canonical tag, then the unqualified base language, then built-in English for the **whole** reading. It never tries another region, strips only part of an unsupported script/region combination, or borrows English terms for a selected language. Thus `fr-CA` selects `fr`; `en-AU` selects `en`; `en-Latn-GB` selects `en` unless that exact script/region provider is registered. A complete `qaa-Latn-ZZ` fixture selects that exact tag, while `qaa-Cyrl-ZZ` uses `qaa`. Language codes retain Foundation’s normalization (including `fra`/`deu`/`spa` aliases). This is a deliberately bounded matching policy, not a full BCP 47 registry or grandfathered-tag lookup. Matching must not guess the language of authored text.

Malformed provider tags, empty symbol/accent names other than [those that may be left out](#names-that-may-be-left-out), incomplete geometry maps, a digit without a name, or an empty name in `ordinalRoots` make the provider ineligible. The core decides this, so every binding accepts the same providers. An empty `ordinalRoots` table is valid: an index without an entry uses the provider's explicit `root` composition. The selected `MathReading.language` is canonical, rather than the requested locale's tag. The original `MathReading.languages` continues to list the five base languages; `supportedLocales` includes built-in regional providers.

### Complete language providers

Implement `MathVocabulary` directly for a new language. `MathSymbols` and `MathAccents` require all named fields in their public initializers, except for [those that may be left out](#names-that-may-be-left-out). The core knows which characters each field names. `MathSpatialWords` requires names for ten digits, literal punctuation, alignment and columns, carry/borrow positions, four strike directions, and all ten long-division frames. Maps must cover every public `MathStackAlignment`, `CarryLocation`, and `LongDivision` case. There is no implicit inherited English vocabulary for a new language.

Every structural composition is a protocol requirement, and all but [those that may be left out](#phrases-that-may-be-left-out) must be written: fractions, powers and scripts, roots, limits and accents, tables and row-count agreement, stack introductions, carries, crossouts, and divisor/dividend/result labels. Already-spoken operands arrive in source order. The `simple`/`closed` flags say where the engine needs explicit boundaries. Put operands and generated words in the language's required order inside each function; select agreement using counts or operand text where that is sufficient. Presentation MathML does not provide arbitrary grammatical gender or the pronunciation/language of an author token.

`phrase([String])` joins already-read parts. Its default removes empty operands and separates nonempty parts with spaces. It is a protocol requirement, so custom joining dispatches through the selected provider even in nested rows. `accent(_:on:)`, `column(_:)`, and `alignment(_:)` also dispatch through the provider; their defaults use only that provider's terminology. Construct functions can implement their own joining policy and explicit endings. Prime sequences use `primed(_:count:)` in one call, allowing language-specific order without quadratic rebuilding; `primed(_:)` is the one-prime convenience. Carry/borrow groups dispatch through `carries(_:)`, whose built-in implementations retain the existing combined carry-or-borrow introduction. An omitted operand is an empty string and must not trigger a fresh source traversal.

Composers are trusted application code. They must return finite output proportional to the bounded operands, must not read the source tree or do automatic translation, and should remove dangling labels where operands are empty. The engine retains its source node/depth/UTF-16-text and thread-stack budgets; it cannot sandbox arbitrary user-supplied Swift functions. Composition must stay bounded: a depth limit alone does not bound stack use or total work.

### Names that may be left out

A vocabulary need not name the 45 [further symbols](speech-wording-audit.md#further-symbols-and-accents), such as ≅ and ⊕, nor an "!" that is no factorial, nor the acute, grave and ring accents and the left and left-right arrows over a base. Without a name, or with an empty one, the symbol is read as it is written, and the accent as a script over or under its base. The built-in vocabularies have them all, and a regional vocabulary inherits those of its base.

| Binding | The names | Left out by |
| --- | --- | --- |
| Swift | `parallel` to `exclamationMark` of `MathSymbols`; `acute`, `grave`, `ring`, `leftArrow` and `leftRightArrow` of `MathAccents` | Not passing them to the initializer |
| Kotlin | `MathWord.PARALLEL` and the values after it | Not putting them in `words` |
| C# | `MathWord.Parallel` and the values after it | Not putting them in `Words` |
| C++ | `Word::parallel` and the values after it | Not putting them in `words` |
| C | `MML_WORD_PARALLEL` and the values after it | An empty text |
| Rust | `FurtherSymbols` and `FurtherAccents` | Not implementing `further_symbols` and `further_accents`, or an empty text |

### Phrases that may be left out

A vocabulary need not have the phrases for [labels, binomials and strikes](#labels-binomials-and-strikes), nor those for [equations, cases, boxes and what is over a base](#equations-cases-boxes-and-what-is-over-a-base). What they are for is then read in the vocabulary's other phrases:

| Phrase | Read without it as |
| --- | --- |
| A numbered line of equations | A row of a table, such as "row 1:" |
| The label of an equation | The label alone |
| A binomial coefficient | A fraction between the names of the parentheses |
| A stack without a line | A fraction |
| Struck content | The content alone |
| Boxed content | The content alone |
| Cases | An opening brace and a table |
| The number of a case | A row of a table |
| Conditions | The conditions alone, with commas between them |
| A quantity | The content alone |
| A base with a script above or below | A script over or under a base |

In Swift these are `equationLine(_:)`, `label(_:)`, `binomial(_:_:simple:)`, `above(_:_:simple:)`, `struck(_:simple:)`, `boxed(_:simple:)`, `cases(_:count:last:)`, `caseLine(_:)`, `conditions(_:)`, `quantity(_:)`, `withAbove(_:_:)` and `withBelow(_:_:)` of `MathVocabulary`, which have defaults, and in Rust the functions of `Vocabulary` with the same names, such as `case_line`. In Kotlin they are `MathPhrase.EQUATION_LINE` and the values after it, in C# `MathPhrase.EquationLine`, in C++ `Phrase::equation_line` and in C `MML_PHRASE_EQUATION_LINE`: a `compose` leaves one out by returning an empty text. The built-in vocabularies have them all, and a regional vocabulary inherits those of its base.

### Where a vocabulary runs

A vocabulary is called while the reading's caller waits. A formula nested deeply can need more stack than the calling thread has left, and the core then goes on with a stack of its own. What that means for a vocabulary, and what comes of an exception from it, depends on the binding:

| Binding | Thread and stack | An exception from a composition |
| --- | --- | --- |
| Swift | The thread that reads. A deep formula on a thread with less than 256 KB of stack left runs on a separate stack of 2 MB. | The protocol's functions do not throw. |
| Kotlin | The thread that reads. A deep formula on a thread with less than 256 KB of stack left is composed on a thread of the package's, which all such readings share. | Ends the reading, which throws it to its caller. |
| C++ | The thread that reads. A deep formula on a thread with less than 256 KB of stack left runs on a separate stack of 2 MB. | Ends the reading, which throws it to its caller. |
| C# | A thread of the library's with 16 MB of stack, for every reading with a host's vocabularies. | Ends the reading, which throws it to its caller. |

So a composition must not wait for a lock that the caller of the reading holds, and must not depend on thread-local values of the calling thread. It must not wait for another thread that parses, lays out or reads, either: in Kotlin that thread may need the one the composition runs on.

### Explicit regional inheritance

Implement `MathRegionalVocabulary` with `typealias Base = ExistingVocabulary` and a distinct `language` tag. Unchanged tables and construct functions forward to that complete base. Override only the regional terms and compositions required by the evidence. For example, a symbol change copies `Base.symbols` and changes a named field; it never rewrites the completed reading, so author text containing the same word remains intact. Author text is never rewritten.

Inherited construct functions retain the base's internal joining. If a region needs different joining or agreement inside a fraction/root/etc., override that construct function as well as any row-level `phrase` policy.

The base may be a provider of the app's or one of the package's built-in types, which conform to `MathBuiltInVocabulary`: `EnglishVocabulary`, `EnglishUnitedKingdomVocabulary`, `FrenchVocabulary`, `GermanVocabulary`, `SpanishVocabulary` and `ItalianVocabulary`. Their words and phrases are the core's, so a regional provider reads as the built-in vocabulary does except for what it overrides:

```swift
enum AustralianVocabulary: MathRegionalVocabulary {
    typealias Base = EnglishUnitedKingdomVocabulary
    static let language = "en-AU"
    static func squared(_ base: String) -> String { phrase(base, "to the power of two") }
}
```

### British English bracket names

The built-in `en-GB` provider uses **round bracket** for `( )`, **square bracket** for `[ ]`, and **curly bracket** for `{ }`. These terms are given for the actual mathematical notation in the [WJEC mathematics glossary, “brackets”](https://glossary.resources.wjec.co.uk/en/mathematics/brackets) (accessed 2026-10-12). The source lists round, rectangular/square, and curly brackets. This engine chooses square and adds its existing open/close boundary words. The UK's [Office for National Statistics punctuation guide](https://service-manual.ons.gov.uk/content/formatting-and-punctuation/punctuation) also distinguishes round and square brackets; that source supports names, not a mathematics speech utterance.

All its other wording is that of English. See the [wording audit](speech-wording-audit.md) for the source evidence and the [developer guide](developer-guide.md#testing-custom-vocabularies) for extension tests.

On Kotlin, C++ and C#, use the built-in vocabulary adapter with an exact supported tag or supply an existing custom provider as the base. A regional provider receives a distinct tag, a map of selected word overrides, and can override the composition method. For example, these providers inherit British English and demonstrate the extension points with illustrative wording.

Kotlin:

```kotlin
val regional = object : MathRegionalVocabulary(
    "en-AU", MathBuiltInVocabulary("en-GB"), mapOf(MathWord.PLUS to "plus")
) {
    override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String =
        if (phrase == MathPhrase.SQUARED) parts[0] + " to the power of two"
        else super.compose(phrase, parts, number, flag)
}
val catalog = MathVocabularyCatalog(listOf(regional))
val reading = node.accessibilityDescription(Locale.forLanguageTag("en-AU"), catalog)
```

C++:

```cpp
class Australian : public RegionalVocabulary {
 public:
  Australian() : RegionalVocabulary("en-AU", std::make_shared<BuiltInVocabulary>("en-GB"),
                                   {{Word::plus, "plus"}}) {}
  std::string compose(Phrase phrase, const std::vector<std::string>& parts,
                      std::int64_t number, bool flag) const override {
    if (phrase == Phrase::squared) return parts[0] + " to the power of two";
    return RegionalVocabulary::compose(phrase, parts, number, flag);
  }
};
const VocabularyCatalog catalog({std::make_shared<Australian>()});
const Reading reading = read(node, "en-AU", catalog);
```

C#:

```csharp
class Australian : MathRegionalVocabulary
{
    public Australian() : base("en-AU", new MathBuiltInVocabulary("en-GB"),
        new Dictionary<MathWord, string> { [MathWord.Plus] = "plus" }) { }

    public override string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag) =>
        phrase == MathPhrase.Squared ? parts[0] + " to the power of two" :
        base.Compose(phrase, parts, number, flag);
}
var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new Australian() });
var reading = node.GetAccessibilityDescription("en-AU", catalog);
```

The adapters inherit the base's accent placement and ordinal roots as well. For exact built-in base tags, see the supported locales. An unknown built-in base tag raises an argument error. For a regional locale absent from the catalog, selection still follows the language and English fallback rules.


## Bounds and limitations

### Bounds

`MathMLNode.parse(xml:)` accepts up to 4 MiB of XML. It accepts predefined XML entities and numeric character references and rejects document type declarations in every encoding. The parser loads no external resources. Your [image provider](#images) decides which `mglyph` sources the document may access.

A formula past a bound is refused with the *limit exceeded* error, `MathLayoutError.limitExceeded` in Swift, which says which bound with a `MathLimit` (`Limit` in C++ and Rust). A formula may be past several, and the error names the first that was found. Use the name for a log or to tell the author what to shorten. A reading leaves out what is past a bound instead, and [names the bound](#incomplete-readings).

| Bound | Maximum | `MathLimit` |
| --- | --- | --- |
| Levels of elements, one in another | 64 | `depth` |
| Elements of a formula | 20,000 | `nodes` |
| Text of the tokens | 50,000 UTF-16 units per formula | `textLength` |
| Bytes of markup | 4 MiB | `markupBytes` |
| Nodes of an XML document, with its comments, processing instructions and text | 100,000 per document | `markupNodes` |
| Attributes in XML, namespace declarations included | 256 per element and 200,000 per document | `elementAttributes`, `attributes` |
| Namespace declarations in scope, counted at each element and again for each declaration and prefixed attribute it has | 4,000,000 per document | `namespaceWork` |
| Elements visited to convert [Content MathML](#content-mathml), each with its children, where one that is shared counts each time | 80,000 per formula | `nodes` |
| Text and attributes of those elements | 4 MiB per formula | `markupBytes` |
| Width, ascent or descent | 50,000 layout units each | `extent` |
| Grid positions and cell comparisons across all tables, including spans | 200,000 per formula | `tableWork` |
| Text and row assembly during line breaking | 2,000,000 UTF-16 units and row parts per layout pass; for rows without text, 200,000,000 row parts in all passes, each part placed in a row counting as 16 | `textWork` |
| Elements laid out again for table cells that wrap or stretch and for stretched operators, in all the passes that fit a formula to its width | 1,000,000 per formula | `repeatedNodes` |
| Attribute names and values [passed down from `mstyle` and `math`](#defaults-from-mstyle-and-math), counted at each element that takes them | 4 MiB per formula | `markupBytes` |
| Elements of a tree built from nodes, where a node under several parents counts once for each | 80,000 per formula | `nodes` |
| Text, attribute names and attribute values of a tree built from nodes, without what `none`, `mprescripts` and annotations that are not drawn hold | 4 MiB per formula | `markupBytes` |

Kotlin writes the names in capitals (`TEXT_LENGTH`), C++ in lowercase (`text_length`), and C# and Rust as `TextLength`. The detail of `MML_STATUS_LIMIT_EXCEEDED` in C is the name with hyphens, `text-length`. Cached work counts at its original cost. A narrow paragraph can exhaust the work budget even when the input is short enough to parse. These bounds do not predict elapsed time. A font whose tables overlap may be refused as `fontUnavailable`. Malformed or zero spans count as one, and row spans stop at the last source row.

### Limitations

- **Legacy glyph index.** MathML 2 calls the `index` of an `mglyph` the position of a glyph in the font. It is read as a character code in the font that `fontfamily` names, as W3C's MathML test suite uses it: `<mglyph fontfamily="Arial" index="99" alt="c"/>` draws Arial's c. A number that counts a font's glyphs would draw another character in each font, and in each version of one.
- **Wrapping and widths.** Numeric tokens and script annotations remain atomic; no breaks occur between adjacent identifiers or inside numbers. Under/over operator bases, movable limits and bases without a breakable row remain atomic. Opposite-direction rows resolve their breaks internally and remain atomic to the enclosing paragraph. Unrecoverable simple-text fast-path segment origins remain atomic. A smaller authored `maxwidth` must be removed/enlarged when retrying at `widestUnbreakableWidth`. `overflow` remains a host concern.
- **Indentation.** Independently wrapped paragraphs export targets to subsequent host output lines; references from their own lines back out to another receiving frame remain unresolved. Fraction/radical arguments, table cells, elementary stacks and under/over arguments retain separate frames. Other formulas and unselected content provide no coordinates. Phantoms do retain their would-be placed geometry. Absent, duplicate, same-line, later-line and otherwise inadmissible targets fall back to `auto`. Unbounded/internal center/right alignment uses a common frame chosen before ID placement; an ID continuation can extend the returned width beyond that frame.
- **Direction and elementary math.** Elementary grids, numeric text and division frames retain their LTR policy under surrounding RTL direction. `decimalpoint` names one character. A number's `mglyph` occupies one column; its `alt` supplies neither a decimal separator nor several digit columns. Division frames are drawn, not font glyphs. The remaining per-schema restrictions and direction-changing scope policies are in [Directionality](#directionality).
- **Tables.** Fixed column floors and content minima can exceed the available width; percentage/fit sizing is a preference above those minima, and oversubscribed percentages reduce toward them. Invalid/negative widths are automatic, unresolved relative table widths are automatic without a finite host, and ordinary MathML length limits apply. Allocation uses a fixed 48-step search, never retries to solve percentages. Stretch neighbor visits share the existing table-work bound, and stretching shares cell-rebuild/stack limits. A label's `columnspan` adds no main-grid columns. Alignment groups in column spans interact only within identical source-column intervals; spans crossing a mixture of scoped and unscoped columns consume their internal markers.
- **Images and legacy glyphs.** Compound text/image and multiple-image tokens have no whole-token italic-correction or accent-attachment metrics. Image metrics are deliberate renderer-specific host metadata, never inferred from pixels, text or `alt`. Legacy font lookup uses installed fonts only; unsupported fonts, variants, indices or legacy dimension/offset combinations use `alt`.
- **Script kerning and MATH adjustments.** Compound expressions, fallback runs and glyph assemblies use zero corner kerning. Device corrections default to off. Variation corrections support GDEF 1.3 with normal signed 16-/8-bit delta rows and `fvar`/`avar` 1.0; unsupported normalization/store formats and malformed records retain unadjusted metrics. See [Fonts](#fonts) for parsing and cache bounds.
- **Speech.** Readings do not infer arithmetic meaning, translate author wording, infer silent/aspirated `h` or unwritten letter pronunciations, or determine author-text language. Custom composers are trusted host code and must produce output proportional to bounded operands. Letter-name usage, regional naturalness and novel spatial wording still need human validation; see [Remaining human review](speech-wording-audit.md#remaining-human-review).

[Documentation index](../README.md#documentation)
