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

MathML Motif typesets, draws and reads presentation MathML in native applications for Apple platforms,
Android and Windows. The [shared Rust core](src/core/README.md) provides mathematical layout, text shaping,
and spoken descriptions for screen readers. Layouts are immutable and thread-safe, so applications can
prepare formulas off the main thread and draw them using the platform's graphics API.

## Installation

| Platform | Language and graphics API | Requirements | Distribution |
| --- | --- | --- | --- |
| Apple | Swift, CoreGraphics/CoreText | iOS, iPadOS or macOS 27+, Swift 6.2 and Xcode 27 | Swift Package Manager |
| Android | Kotlin, Android Canvas | Android 12 (API level 31)+ | Android library archive (AAR) |
| Windows | C++, Direct2D/DirectWrite | Windows 10, C++17 | Architecture-specific SDK archive |
| Windows | C#, Direct2D or pixel buffer | Windows 10, .NET 10 | NuGet package with x64 and ARM64 native libraries |

Get the packages from [GitHub Releases](https://github.com/vocaro/mathml-motif/releases). The
cross-platform release workflow builds the Android and Windows packages for new releases; they can
also be built from any checkout. Select your platform's guide for installation, fonts, and build
instructions.

- [Apple/Swift](doc/usage.md): add `.package(url: "https://github.com/vocaro/mathml-motif.git", from: "1.0.0")` and depend on the `MathMLMotif` product.
- [Android/Kotlin](doc/android.md): extract the AAR from the Android release archive or build it from source.
- [Windows/C++ and C#](doc/windows.md): use the Windows SDK archive or local NuGet package, or build from source.

Developers consuming packaged binaries do not need Rust. Contributors can build the core for each
platform and select its [native backends](doc/native-backends.md).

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

See the platform guides for [Apple](doc/usage.md), [Android](doc/android.md), and
[Windows](doc/windows.md) for layout bounds, drawing contexts, fonts, and spoken readings.

## Rendering examples

Rendered by MathML Motif on macOS 27 with STIX Two Math at 28 points.
The PNGs use a white background and 2× resolution.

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

The [MathML files](doc/examples/mathml) and [macOS renderer](doc/examples/RenderGallery.swift)
are included; see [how to regenerate the images](doc/usage.md#regenerating-the-readme-gallery).

## Documentation

- [Apple](doc/usage.md): the Swift package, parsing, layout and drawing.
- [Android](doc/android.md): the Kotlin package, its fonts and how to build it.
- [Windows](doc/windows.md): the C++ and C# packages and the library they load.
- [Line breaking](doc/line-breaking.md): wrapping formulas and placing rows.
- [Table alignment groups](doc/alignment-groups.md): internal alignment points and staged interactions.
- [Images](doc/images.md): supplying images for `mglyph`.
- [Spoken readings](doc/speech.md): accessibility and language selection.
- [Speech wording audit](doc/speech-wording-audit.md): sources for the spoken wording, and what still needs review by native speakers.
- [Native-speaker review packet](tools/speechreview): generates recorded readings, rendered examples and a checklist for that review.
- [Supported markup](doc/markup.md): elements, attributes and layout rules.
- [Fonts](doc/fonts.md): font selection and fallbacks.
- [Bounds and limitations](doc/limits.md): input limits and unsupported behavior.
- [Directionality](doc/directionality.md): RTL schemas, token shaping and mixed nesting.
- [Elementary direction](doc/elementary-direction.md): RTL token contents and MathML 3's LTR columns.
- [Gate bounds and measurements](doc/gate-measurements.md): why the gate's limits are what they are.
- [Concurrent layout performance](doc/concurrent-layout.md): runtime ownership costs and measured limits.
- [Platform performance baselines](doc/platform-baselines.md): package sizes, layout and rendering timings, and concurrency across the native bindings.
- [Native backends](doc/native-backends.md): platform implementation selection and build-time overrides.
- [External validation](doc/external-validation.md): pinned standards, reference rendering, font checks and corpus sampling.
- [Notices](doc/notices.md): speech attribution, redistribution instructions, specification and
  font acknowledgments.
- [Swift examples](doc/examples): source code linked from the guides.
- [Changelog](CHANGELOG.md): release history.
- [Contributing](CONTRIBUTING.md) and [security](SECURITY.md): building, testing and reporting vulnerabilities.

## License

Copyright 2026 Vocaro Technologies LLC\
[MIT License](LICENSE)
