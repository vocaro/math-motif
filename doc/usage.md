# Usage

See [Drawing.swift](examples/Drawing.swift) for the complete Swift example.

- `MathMLNode` is a parser-independent tree. Build it from your own DOM, or parse XML with
  `MathMLNode.parse(xml:)`.
- `MathLayout` is immutable and thread-safe.
- Unsupported markup throws `MathLayoutError.unsupported(element)`; show the formula's `alttext`
  instead. `accessibilityDescription` is a spoken reading for formulas without one.

## Regenerating the README gallery

The [README gallery](../README.md#rendering-examples) renders the checked-in
[MathML examples](examples/mathml) with [RenderGallery.swift](examples/RenderGallery.swift).
On macOS 27 with Xcode 27, run these commands from the repository root:

```sh
scripts/build-rust-core.sh macos
swift build
gallery_build="$(swift build --show-bin-path)"
swiftc -swift-version 6 -target "$(uname -m)-apple-macosx27.0" -parse-as-library \
  -I "$gallery_build" -L "$gallery_build" -lMathMLMotif -lmathml_motif \
  -I rust/apple/CMathMLMotif.xcframework/macos-arm64/Headers/CMathMLMotif \
  doc/examples/RenderGallery.swift -o .build/render-gallery
.build/render-gallery
```

This writes four PNGs to `doc/renderings/`, each centered on a white canvas at 2× resolution.
The gallery's three use STIX Two Math at 28 points on a 320 × 120-point canvas; the quick start's
result uses 17 points, as its code does, on a 120 × 80-point canvas. If you change a MathML
example, update the corresponding markup in the README as well.

[Documentation index](../README.md#documentation)
