# Math Motif (Rust)

Math Motif parses LaTeX and presentation MathML, lays out formulas with OpenType MATH fonts, and generates spoken descriptions for assistive technology.

The Rust library exposes the layout and speech engine used by the Apple, Android, and Windows bindings. It produces positioned drawing items that a host can draw into its own graphics context.

## Spoken descriptions

```rust
use math_motif::{latex, mathml, speech};

let formula = latex::parse(br"\frac{a}{b}").unwrap();
let reading = speech::read(&formula, "en-GB", speech::Catalog::standard());
assert_eq!(reading.language, "en-GB");

let mathml = mathml::parse(b"<math><mi>x</mi><mo>+</mo><mn>1</mn></math>").unwrap();
let french = speech::read(&mathml, "fr", speech::Catalog::standard());
assert_eq!(french.language, "fr");
```

## Layout

Load a font using `font::Face`, create a `font::FontStack`, and call
`layout::layout` with a `layout::Style`. The result contains positioned glyphs, rules,
and other drawing items in points, with a positive upward y-axis. The host is responsible
for drawing and supplying any image attachments.

The default features enable LaTeX, system font discovery, and Rust implementations
of text segmentation, directionality, encoding, and XML parsing. Native backend
features are for hosts that supply the corresponding platform services.

See the [source repository](https://github.com/vocaro/math-motif) for the platform
bindings, user guide, developer guide, and shared integration tests.

## License

Math Motif is MIT licensed. See [LICENSE](LICENSE) and the included
[third-party notices](licenses/THIRD_PARTY_NOTICES.md) and license files.
