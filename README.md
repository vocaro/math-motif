<p align="center">
  <a href="doc/brand/mathml-motif.svg#gh-light-mode-only">
    <img src="doc/brand/mathml-motif.svg" width="144" height="144" alt="MathML Motif logo">
  </a>
  <a href="doc/brand/mathml-motif-dark.svg#gh-dark-mode-only">
    <img src="doc/brand/mathml-motif-dark.svg" width="144" height="144" alt="MathML Motif logo">
  </a>
</p>

<h1 align="center">MathML Motif</h1>

<p align="center">
  A portable engine for mathematical typography.
</p>

MathML Motif typesets, draws and reads presentation MathML in native applications for Apple platforms, Android and Windows. The [shared Rust core](doc/developer-guide.md#rust-core) provides mathematical layout, text shaping, and spoken descriptions for screen readers. Layouts are immutable and thread-safe, so applications can prepare formulas off the main thread and draw them using the platform's graphics API.

## Installation

| Platform | Language and graphics API | Requirements | Distribution |
| --- | --- | --- | --- |
| Apple | Swift, CoreGraphics/CoreText | iOS, iPadOS or macOS 27+, Swift 6.2 and Xcode 27 | Swift Package Manager |
| Android | Kotlin, Android Canvas | Android 12 (API level 31)+ | Android library archive (AAR) |
| Windows | C++, Direct2D/DirectWrite | Windows 10, C++17 | Architecture-specific SDK archive |
| Windows | C#, Direct2D or pixel buffer | Windows 10, .NET 10 | NuGet package with x64 and ARM64 native libraries |

Choose a package from [GitHub Releases](https://github.com/vocaro/mathml-motif/releases). The platform guides cover installation and drawing.

- [Apple with Swift](doc/user-guide.md#apple) uses the `MathMLMotif` product in Swift Package Manager.
- [Android with Kotlin](doc/user-guide.md#android) uses the AAR in the Android release archive.
- [Windows with C++ or C#](doc/user-guide.md#windows) uses the SDK archive or NuGet package.

Packaged binaries require no Rust installation. To build from source, see the [developer guide](doc/developer-guide.md#requirements).

## Features

- Native drawing with CoreGraphics, Android Canvas, or Direct2D.
- Fractions, radicals, scripts, stretchy operators, tables and elementary math.
- Inherited RTL layout with mixed-direction token shaping and local overrides.
- Automatic line breaking and individual rows for inline placement.
- Host-supplied images for `mglyph`.
- Spoken readings in English, French, German, Spanish and Italian.
- Immutable layouts and bounded parsing of untrusted MathML.

## Quick start

Parse the same MathML expression on each platform, then draw it using the application's native context.

### Swift

```swift
import CoreGraphics
import Foundation
import MathMLMotif

// `context` is the CGContext supplied by your drawing code.
let markup = #"<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"#
let formula = try MathMLNode.parse(xml: Data(markup.utf8))
let layout = try MathLayout(formula, style: MathStyle(
    fontSize: 28, color: CGColor(gray: 0, alpha: 1), isDisplay: true))
layout.draw(in: context, baselineOrigin: CGPoint(x: 0, y: layout.descent))
```

### Kotlin

```kotlin
import com.vocaro.mathmlmotif.MathLayout
import com.vocaro.mathmlmotif.MathMLNode
import com.vocaro.mathmlmotif.MathStyle

val markup = """<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"""
val formula = MathMLNode.parse(markup.toByteArray())
val layout = MathLayout(formula, MathStyle(fontSize = 28f, isDisplay = true))
layout.draw(canvas, 0f, layout.ascent)
```

### C++

```cpp
#include "mathml_motif.hpp"

namespace mm = mathml_motif;
mm::Node formula = mm::Node::parse(R"(<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>)");
mm::Style style;
style.font_size = 28;
style.is_display = true;
mm::Layout layout(formula, style);
layout.draw(render_target, 0, layout.ascent());
```

### C#

```csharp
using MathMLMotif;

MathMLNode formula = MathMLNode.Parse("<math display=\"block\"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"u8);
using var layout = new MathLayout(formula, new MathStyle(28) { IsDisplay = true });
layout.Draw(renderTarget, 0, layout.Ascent);
```

<p align="center"><img src="doc/renderings/quick-start.png" width="160" height="120" alt="The fraction a over b squared"></p>

See [Placing a formula](doc/user-guide.md#placing-a-formula) for a comparison of baseline coordinates across platforms.

### LaTeX math input

Builds accept both MathML and LaTeX math by default. Select `MATHML_MOTIF_INPUT_FORMATS=mathml` or `latex` to include a single parser. For example, Swift callers can use `try MathMLNode.parse(latex: #"\frac{a}{b^2}"#)` and pass the resulting node to the existing layout and speech APIs. The [developer guide](doc/developer-guide.md#input-formats) describes the supported syntax, other platform entry points, and build options.

## Rendering examples

Rendered by MathML Motif on macOS 27 with STIX Two Math at 28 points. The PNGs use a white background and 2× resolution.

<table>
<tr><th align="left">MathML</th><th align="center">macOS rendering</th></tr>
<tr>
<td><strong>Fractions, radicals and scripts</strong><pre><code>&lt;math display="block"&gt;
  &lt;mi&gt;x&lt;/mi&gt;&lt;mo&gt;=&lt;/mo&gt;
  &lt;mfrac&gt;
    &lt;mrow&gt;
      &lt;mo&gt;−&lt;/mo&gt;&lt;mi&gt;b&lt;/mi&gt;&lt;mo&gt;±&lt;/mo&gt;
      &lt;msqrt&gt;
        &lt;msup&gt;&lt;mi&gt;b&lt;/mi&gt;&lt;mn&gt;2&lt;/mn&gt;&lt;/msup&gt;
        &lt;mo&gt;−&lt;/mo&gt;&lt;mn&gt;4&lt;/mn&gt;&lt;mi&gt;a&lt;/mi&gt;&lt;mi&gt;c&lt;/mi&gt;
      &lt;/msqrt&gt;
    &lt;/mrow&gt;
    &lt;mrow&gt;&lt;mn&gt;2&lt;/mn&gt;&lt;mi&gt;a&lt;/mi&gt;&lt;/mrow&gt;
  &lt;/mfrac&gt;
&lt;/math&gt;</code></pre></td>
<td align="center"><img src="doc/renderings/quadratic.png" width="320" height="120" alt="Quadratic formula with a fraction, square root and superscript"></td>
</tr>
<tr>
<td><strong>Tables and stretchy fences</strong><pre><code>&lt;math display="block"&gt;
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
<td><strong>Annotated stretchy operators</strong><pre><code>&lt;math display="block"&gt;
  &lt;mi&gt;A&lt;/mi&gt;
  &lt;mover&gt;
    &lt;mo&gt;→&lt;/mo&gt;
    &lt;mtext&gt;reaction&lt;/mtext&gt;
  &lt;/mover&gt;
  &lt;mi&gt;B&lt;/mi&gt;
&lt;/math&gt;</code></pre></td>
<td align="center"><img src="doc/renderings/annotated-arrow.png" width="320" height="120" alt="A reaction arrow from A to B with reaction written above it"></td>
</tr>
</table>

The [MathML files](doc/examples/mathml) and [macOS renderer](doc/examples/RenderGallery.swift) are included; see [how to regenerate the images](doc/developer-guide.md#regenerating-the-readme-gallery).

## Documentation

- [User guide](doc/user-guide.md) covers [supported markup](doc/user-guide.md#supported-markup), [line breaking](doc/user-guide.md#line-breaking), [speech](doc/user-guide.md#spoken-readings) and [limits](doc/user-guide.md#bounds-and-limitations). See also the [Swift examples](doc/examples).
- [Developer guide](doc/developer-guide.md) covers builds, tests, the [Rust core](doc/developer-guide.md#rust-core), the [C interface](doc/developer-guide.md#c-interface) and [platform backends](doc/developer-guide.md#native-backends).
- [Related work](doc/related-work.md) compares native renderers, web typesetting and math accessibility tools.
- [Performance and benchmarks](doc/performance.md) and the [speech wording audit](doc/speech-wording-audit.md) document measurements, sources and [open review questions](doc/speech-wording-audit.md#remaining-human-review).
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

## License

Copyright 2026 Vocaro Technologies LLC\
[MIT License](LICENSE) · [Third-party notices and redistribution](doc/licenses/THIRD_PARTY_NOTICES.md#redistributing-mathmlmotif)
