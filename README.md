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

MathML Motif typesets and draws presentation MathML in native iOS, iPadOS and macOS apps.
It uses the system's STIX Two Math font and draws into any `CGContext`.
Its [cross-platform Rust core](rust/README.md) lays out formulas and generates descriptions for screen readers.
Layouts are immutable and thread-safe, so you can prepare formulas off the main thread.

The same core is packaged for [Android](doc/android.md), as a Kotlin library that draws into any
`Canvas`, and for [Windows](doc/windows.md), as a C++ header and a C# library that draw with Direct2D.
Nothing is released for them yet: build them from a checkout.

Requires iOS/iPadOS or macOS 27+, Swift 6.2 and Xcode 27. Add the package to your app with Swift
Package Manager:

```swift
.package(url: "https://github.com/vocaro/mathml-motif.git", from: "1.0.0")
```

and depend on the `MathMLMotif` product. Each release carries the Rust core built for Macs, the iOS
simulator and iOS devices, which SwiftPM downloads; you do not need Rust. To work on the library itself,
see [contributing](CONTRIBUTING.md).

## Features

- Native drawing with CoreText and CoreGraphics.
- Fractions, radicals, scripts, stretchy operators, tables and elementary math.
- Inherited RTL layout with mixed-direction token shaping and local overrides.
- Automatic line breaking and individual rows for inline placement.
- Host-supplied images for `mglyph`.
- Spoken readings in English, French, German, Spanish and Italian.
- Immutable layouts and bounded parsing of untrusted MathML.

## Quick start

Parse a formula, create a layout, then draw it into a context whose y axis points up:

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

<p align="center"><img src="doc/renderings/quick-start.png" width="160" height="120" alt="The fraction a over b squared"></p>

See the [usage guide](doc/usage.md) and [complete drawing example](doc/examples/Drawing.swift)
for layout bounds, parsing and spoken readings.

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

- [Usage](doc/usage.md): parsing, layout and drawing.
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
