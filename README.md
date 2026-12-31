<p align="center">
  <a href="doc/brand/math-motif-wordmark.png#gh-light-mode-only"><img src="doc/brand/math-motif-wordmark.png" width="640" height="320" alt="Math Motif"></a>
  <a href="doc/brand/math-motif-wordmark-dark.png#gh-dark-mode-only"><img src="doc/brand/math-motif-wordmark-dark.png" width="640" height="320" alt="Math Motif"></a>
</p>

<p align="center">
  A portable engine for mathematical typography.
</p>

Math Motif typesets, draws and reads **LaTeX math and MathML** in native applications for Apple platforms, Android and Windows. The [shared Rust core](doc/developer-guide.md#rust-core) provides mathematical layout, text shaping, and spoken descriptions for screen readers. Layouts are immutable and thread-safe, so applications can prepare formulas off the main thread and draw them using the platform's graphics API.

## Installation

| Platform | Language and graphics API | Requirements | Distribution |
| --- | --- | --- | --- |
| Apple | Swift, CoreGraphics/CoreText | iOS/iPadOS 17+ or macOS 14+ on arm64, Swift 6.2+ | Swift Package Manager |
| Android | Kotlin, Android Canvas | Android 12 (API level 31)+ | Maven Central or Android library archive (AAR) |
| Windows | C++, Direct2D/DirectWrite | Windows 10+, C++17 | Architecture-specific SDK archive |
| Windows | C#, Direct2D or pixel buffer | Windows 10+, .NET 10 | NuGet package with x64 and ARM64 native libraries |

Choose a binding below to draw in an existing app. Packaged binaries require no Rust installation. To build from source, see the [developer guide](doc/developer-guide.md#requirements).

Try the [interactive native galleries](doc/examples/native/README.md) for iOS, iPadOS, macOS, Android and Windows.

## Features

- LaTeX math and MathML input, both [presentation and content](doc/user-guide.md#content-mathml) markup, with build-time selection of one or both parsers.
- Native drawing with CoreGraphics, Android Canvas, or Direct2D.
- Fractions, radicals, scripts, stretchy operators, tables and elementary math.
- Inherited RTL layout with mixed-direction token shaping and local overrides.
- Automatic line breaking and individual rows for inline placement.
- The boxes of elements that have an `id` or an `href`, for following links and outlining parts of a formula.
- Host-supplied images for `mglyph`.
- Spoken readings in English, French, German, Spanish and Italian.
- Immutable layouts and bounded parsing of untrusted mathematical input.

## Quick start

Parse a LaTeX expression and draw it using the platform’s native graphics context.

<p align="center"><img src="doc/renderings/quick-start.png" width="160" height="120" alt="The fraction a over b squared"></p>

### Swift

In Xcode, choose File → Add Package Dependencies, enter `https://github.com/vocaro/math-motif.git` and select version 2.0.1 or later. Add the `MathMotif` product to your app target. Build for arm64 only, including on the simulator.

Use a `CGContext` with y increasing upward. In a UIKit view’s `draw(_:)`, unwrap `UIGraphicsGetCurrentContext()` as `context`, save its graphics state, call `context.translateBy(x: 0, y: bounds.height)` and then `context.scaleBy(x: 1, y: -1)`. Restore the state after drawing. Put the throwing statements in a throwing helper or a `do`/`catch` block.

```swift
import CoreGraphics
import Foundation
import MathMotif

// `context` is the CGContext supplied by your drawing code.
let formula = try MathMLNode.parse(latex: #"\frac{a}{b^2}"#)
let layout = try MathLayout(formula, style: MathStyle(
    fontSize: 28, color: CGColor(gray: 0, alpha: 1), isDisplay: true))
layout.draw(in: context, baselineOrigin: CGPoint(x: 0, y: layout.descent))
```

### Kotlin

Include `google()` and `mavenCentral()` in the project's dependency repositories. In the app module's `build.gradle.kts`, add `implementation("com.vocaro:math-motif:2.0.1")` inside `dependencies { ... }` and sync Gradle. The [Maven Central package](https://central.sonatype.com/artifact/com.vocaro/math-motif) at 2.0.1 supports arm64-v8a, armeabi-v7a and x86_64. Version 3.0 requires a 64-bit app process (`arm64-v8a` or `x86_64`) on Android 12 (API 31) or later.

Place the imports at the top of the file and the drawing code in a view's `onDraw(canvas: android.graphics.Canvas)`. The font size is in pixels.

```kotlin
import com.vocaro.mathmotif.MathLayout
import com.vocaro.mathmotif.MathMLNode
import com.vocaro.mathmotif.MathStyle

val formula = MathMLNode.parseLatex("""\frac{a}{b^2}""")
val layout = MathLayout(formula, MathStyle(fontSize = 28f, isDisplay = true))
layout.draw(canvas, 0f, layout.ascent)
```

### C++

Extract the Windows SDK ZIP for your app's architecture (x64 or ARM64) from [GitHub Releases](https://github.com/vocaro/math-motif/releases). Add its `include/` directory to the compiler's include path, link `lib/math_motif_windows.dll.lib` and copy `bin/math_motif_windows.dll` beside the executable.

With the 2.0.1 SDK, add `/DNOMINMAX` to the MSVC command line so the Windows headers leave `std::min` and `std::max` available.

Call `draw_fraction` with a Direct2D render target between `BeginDraw` and `EndDraw`.

```cpp
#include <d2d1.h>
#include "math_motif.hpp"

namespace mm = math_motif;
void draw_fraction(ID2D1RenderTarget *render_target) {
    mm::Node formula = mm::Node::parse_latex(R"(\frac{a}{b^2})");
    mm::Style style(28);
    style.is_display = true;
    mm::Layout layout(formula, style);
    layout.draw(render_target, 0, layout.ascent());
}
```

### C#

Run `dotnet add package MathMotif` in your .NET 10 project directory. The [NuGet package](https://www.nuget.org/packages/MathMotif) includes the native DLL for Windows x64 and ARM64.

Pass the native `ID2D1RenderTarget` pointer as `renderTarget` between `BeginDraw` and `EndDraw`.

```csharp
using System;
using MathMotif;

static void DrawFraction(IntPtr renderTarget)
{
    MathMLNode formula = MathMLNode.ParseLatex(@"\frac{a}{b^2}");
    using var layout = new MathLayout(formula, new MathStyle(28) { IsDisplay = true });
    layout.Draw(renderTarget, 0, layout.Ascent);
}
```

See [Placing a formula](doc/user-guide.md#placing-a-formula) for the baseline on each platform and [Contracts](doc/user-guide.md#contracts) for units, thread use, lifetimes and errors.

### Choosing an input format

Builds accept both MathML and LaTeX math by default. Select `MATH_MOTIF_INPUT_FORMATS=mathml` or `latex` to include a single parser. For example, Swift callers can use `try MathMLNode.parse(latex: #"\frac{a}{b^2}"#)` and pass the resulting node to the existing layout and speech APIs. The [developer guide](doc/developer-guide.md#input-formats) describes the supported syntax, other platform entry points, and build options.

## Rendering examples

Rendered by Math Motif on macOS 27 with STIX Two Math at 28 points. The PNGs use a white background and 2× resolution.

<table>
<tr><th align="left">Input</th><th align="center">macOS rendering</th></tr>
<tr>
<td><strong>MathML · Matrix and stretchy fences</strong><pre><code>&lt;math display="block"&gt;
  &lt;mi&gt;A&lt;/mi&gt;&lt;mo&gt;=&lt;/mo&gt;
  &lt;mfenced open="[" close="]"&gt;
    &lt;mtable&gt;
      &lt;mtr&gt;
        &lt;mtd&gt;&lt;mi&gt;a&lt;/mi&gt;&lt;/mtd&gt;&lt;mtd&gt;&lt;mi&gt;b&lt;/mi&gt;&lt;/mtd&gt;
      &lt;/mtr&gt;
      &lt;mtr&gt;
        &lt;mtd&gt;&lt;mi&gt;c&lt;/mi&gt;&lt;/mtd&gt;&lt;mtd&gt;&lt;mi&gt;d&lt;/mi&gt;&lt;/mtd&gt;
      &lt;/mtr&gt;
    &lt;/mtable&gt;
  &lt;/mfenced&gt;
&lt;/math&gt;</code></pre></td>
<td align="center"><img src="doc/renderings/matrix.png" width="320" height="120" alt="A equals a two by two matrix with entries a, b, c and d"></td>
</tr>
<tr>
<td><strong>MathML · Annotated reaction arrow</strong><pre><code>&lt;math display="block"&gt;
  &lt;mi&gt;A&lt;/mi&gt;
  &lt;mover&gt;
    &lt;mo&gt;→&lt;/mo&gt;
    &lt;mtext&gt;reaction&lt;/mtext&gt;
  &lt;/mover&gt;
  &lt;mi&gt;B&lt;/mi&gt;
&lt;/math&gt;</code></pre></td>
<td align="center"><img src="doc/renderings/annotated-arrow.png" width="320" height="120" alt="A reaction arrow from A to B with reaction written above it"></td>
</tr>
<tr>
<td><strong>LaTeX · Quadratic formula</strong><pre><code>x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}</code></pre></td>
<td align="center"><img src="doc/renderings/quadratic.png" width="320" height="120" alt="Quadratic formula with a fraction, square root and superscript"></td>
</tr>
<tr>
<td><strong>LaTeX · Definite integral</strong><pre><code>\int_{0}^{\pi} \sin\,x\,dx = 2</code></pre></td>
<td align="center"><img src="doc/renderings/integral.png" width="320" height="120" alt="Integral of sine x from zero to pi equals two"></td>
</tr>
</table>

The [MathML files](doc/examples/mathml), [LaTeX files](doc/examples/latex), and [macOS renderer](doc/examples/RenderGallery.swift) are included; see [how to regenerate the images](doc/developer-guide.md#regenerating-the-readme-gallery).

### Comparison with other renderers

Math Motif aims to be fast and portable, and also to set math correctly and well. A dot belongs just above its letter, a bar over the whole expression that it covers, and a limit at the corner of its bracket, as in a carefully typeset book. Established renderers miss some of these details, even in everyday notation, as these selected examples show.

<table>
<thead><tr><th align="left">Renderer</th><th align="left">Its drawing</th><th align="left">Math Motif</th></tr></thead>
<tbody><tr>
<td>Chrome 159</td>
<td><img src="doc/renderings/comparison/de-morgan-chrome.png" width="300" alt="De Morgan's law drawn by Chrome"></td>
<td><img src="doc/renderings/comparison/de-morgan-math-motif.png" width="300" alt="De Morgan's law drawn by Math Motif"></td>
</tr></tbody>
<tbody><tr>
<td>Safari 27.3</td>
<td><img src="doc/renderings/comparison/oscillator-safari.png" width="300" alt="Damped oscillator drawn by Safari"></td>
<td><img src="doc/renderings/comparison/oscillator-math-motif.png" width="300" alt="Damped oscillator drawn by Math Motif"></td>
</tr></tbody>
<tbody><tr>
<td>Firefox 162</td>
<td><img src="doc/renderings/comparison/cube-roots-firefox.png" width="300" alt="Sum of cube roots drawn by Firefox"></td>
<td><img src="doc/renderings/comparison/cube-roots-math-motif.png" width="300" alt="Sum of cube roots drawn by Math Motif"></td>
</tr></tbody>
<tbody><tr>
<td>SwiftMath c4e9bd8</td>
<td><img src="doc/renderings/comparison/cardano-swiftmath.png" width="300" alt="Cardano's formula drawn by SwiftMath"></td>
<td><img src="doc/renderings/comparison/cardano-math-motif.png" width="300" alt="Cardano's formula drawn by Math Motif"></td>
</tr></tbody>
<tbody><tr>
<td>SwiftMath c4e9bd8</td>
<td><img src="doc/renderings/comparison/integral-evaluated-swiftmath.png" width="300" alt="Definite integral drawn by SwiftMath"></td>
<td><img src="doc/renderings/comparison/integral-evaluated-math-motif.png" width="300" alt="Definite integral drawn by Math Motif"></td>
</tr></tbody>
<tbody><tr>
<td>MathJax 4.1</td>
<td><img src="doc/renderings/comparison/rtl-quadratic-mathjax.png" width="300" alt="Quadratic formula in Arabic drawn by MathJax"></td>
<td><img src="doc/renderings/comparison/rtl-quadratic-math-motif.png" width="300" alt="Quadratic formula in Arabic drawn by Math Motif"></td>
</tr></tbody>
<tbody><tr>
<td>Chrome 159</td>
<td><em>not supported</em></td>
<td><img src="doc/renderings/comparison/cancellation-math-motif.png" width="300" alt="Cancellation drawn by Math Motif"></td>
</tr></tbody>
<tbody><tr>
<td>KaTeX 0.19</td>
<td><em>not supported</em></td>
<td><img src="doc/renderings/comparison/long-division-short-math-motif.png" width="300" alt="Long division drawn by Math Motif"></td>
</tr></tbody>
</table>

The [record of the run](doc/renderings/comparison/report.json) has every version, font and formula's markup. See [how the pictures are made](doc/developer-guide.md#contact-sheet).

## Documentation

- [User guide](doc/user-guide.md) covers [supported markup](doc/user-guide.md#supported-markup), [line breaking](doc/user-guide.md#line-breaking), [speech](doc/user-guide.md#spoken-readings) and [limits](doc/user-guide.md#bounds-and-limitations). See [LaTeX input](doc/user-guide.md#latex-input) and the [Swift examples](doc/examples).
- [Developer guide](doc/developer-guide.md) covers builds, tests, the [Rust core](doc/developer-guide.md#rust-core), the [C interface](doc/developer-guide.md#c-interface) and [platform backends](doc/developer-guide.md#native-backends).
- [Related work](doc/related-work.md) compares native renderers, web typesetting and math accessibility tools.
- [Performance and benchmarks](doc/performance.md) and the [speech wording audit](doc/speech-wording-audit.md) document measurements, sources and [open review questions](doc/speech-wording-audit.md#remaining-human-review).
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

## License

Copyright 2026 Vocaro Technologies LLC\
[MIT License](LICENSE) · [Third-party notices and redistribution](doc/licenses/THIRD_PARTY_NOTICES.md#redistributing-mathmotif)
