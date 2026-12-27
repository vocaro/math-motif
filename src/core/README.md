# Math Motif (Rust)

Math Motif parses LaTeX and presentation MathML, lays out formulas with OpenType MATH fonts, and generates spoken descriptions for assistive technology.

The Rust library exposes the layout and speech engine used by the Apple, Android, and Windows bindings. It produces positioned drawing items that a host can draw into its own graphics context.

`latex::parse` and `mathml::parse` read markup into the same tree, a `mathml::Node`, which
`speech::read` reads aloud and `layout::lines` lays out. The examples use the default features.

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

Layout takes its measures from a font with an OpenType MATH table, such as STIX Two Math.
The crate carries no font: the host supplies the bytes of one. Load them as a `font::Face`,
make a `font::FontStack` of it, and call `layout::lines` with a `layout::Style` and the
width of the line. The result is a `display::DisplayList`: the size of the layout, its rows,
each with what it draws, and the faces it draws with. A row draws glyph runs, rectangles, paths,
and places for images, in points, with a positive upward y-axis, and says where the elements
with an `id` or an `href` are. `DisplayList::draw_commands` lists what the rows draw with the
origin of each item. `layout::layout` lays a formula out as one row, which nothing breaks. The
host is responsible for drawing and supplying any image attachments.

```rust
use std::sync::Arc;

use math_motif::display::Item;
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Point;
use math_motif::latex;
use math_motif::layout::{Style, lines};

// STIX Two Math comes with macOS. Any font with a MATH table will do.
let Ok(font) = std::fs::read("/System/Library/Fonts/Supplemental/STIXTwoMath.otf") else { return };
// The first face in the file, with no variation settings.
let face = Face::new(font.into(), 0, &[]).expect("an OpenType font");
let fonts = FontStack::new(Arc::new(face));

let formula = latex::parse(br"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}").unwrap();
// A displayed formula at 20 points, in rows at most 300 points wide.
let style = Style { display: true, ..Style::new(20.0) };
let layout = lines(&formula, &fonts, &style, 300.0, None).unwrap();
assert!(layout.rows.len() == 1 && layout.width <= 300.0);

// What the rows draw. Each origin is relative to the left end of the first row's baseline.
let commands = layout.draw_commands(Point::default());
let (mut glyphs, mut bars) = (0, 0);
for command in &commands {
    let (x, y) = (command.origin.x, command.origin.y);
    match command.item {
        // Glyphs of one face, at `run.size` points to the em.
        Item::Glyphs(run) => {
            let face = &layout.fonts[run.font];
            for (glyph, position) in run.glyphs.iter().zip(&run.positions) {
                assert!(u32::from(*glyph) < face.glyph_count());
                let _origin = (x + position.x, y + position.y);
                glyphs += 1;
            }
        }
        // A filled rectangle: here the fraction's bar.
        Item::Rect(rect, _color) => {
            let _filled = rect.offset(x, y);
            bars += 1;
        }
        // A path to fill or stroke, as the root's sign is here, a dashed path, or an image.
        Item::Path { .. } | Item::Dashes { .. } | Item::Image { .. } => {}
        // `draw_commands` lists what a group holds in the group's place.
        Item::Group { .. } => unreachable!(),
    }
}
assert!(glyphs >= 13 && bars >= 1);
```

The layout's `width`, `ascent` and `descent` are the extents of all its rows from the left
end of the first row's baseline. A host whose y-axis points down, with the layout's top left
corner at (`left`, `top`), draws the point (x, y) at (`left` + x, `top` + `ascent` − y).

With the `system-fonts` feature, `font::SystemFonts` is a `font::Fallback` that finds the
characters a stack's faces lack in the fonts of the operating system. Pass it to
`FontStack::with_fallback`.

## Features

The default features enable LaTeX, system font discovery, and Rust implementations
of text segmentation, directionality, encoding, and XML parsing. Native backend
features are for hosts that supply the corresponding platform services.

See the [source repository](https://github.com/vocaro/math-motif) for the platform
bindings, user guide, developer guide, and shared integration tests.

## License

Math Motif is MIT licensed. See [LICENSE](https://github.com/vocaro/math-motif/blob/main/src/core/LICENSE)
and the included [third-party notices](https://github.com/vocaro/math-motif/blob/main/src/core/licenses/THIRD_PARTY_NOTICES.md)
and license files.
