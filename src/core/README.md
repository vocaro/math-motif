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
let style = Style::new(20.0).with_display(true);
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
        // A later version of the crate can add an item.
        _ => {}
    }
}
assert!(glyphs >= 13 && bars >= 1);
```

The layout's `width`, `ascent` and `descent` are the extents of all its rows from the left
end of the first row's baseline. A host whose y-axis points down, with the layout's top left
corner at (`left`, `top`), draws the point (x, y) at (`left` + x, `top` + `ascent` − y).

With the `system-fonts` feature, `font::SystemFonts` is a `font::Fallback` that finds the
characters a stack's faces lack in the fonts of the operating system. Pass it to
`FontStack::with_fallback`. The first font that markup names makes it
read the names of every installed font.

## Modules

| Module | What it has |
| --- | --- |
| `latex` | `parse`, with the `latex` feature |
| `mathml` | `parse`, `parse_with_decoder` for a host that decodes legacy encodings itself, and the tree of `Node`s, which a host can also build |
| `font` | `Face`, `FontStack`, `Fallback`, `SystemFonts`, and `Tag`, which names the axis of a variation setting |
| `layout` | `layout`, `lines`, `Style`, and the `Image`s that a host has for `mglyph` elements |
| `display` | `DisplayList`, its `Row`s and what they draw: `Item`, `GlyphRun`, `Color` |
| `geometry` | Points, rectangles, transforms and paths |
| `speech` | `read`, `Reading`, the `Catalog` of vocabularies, the built-in ones, and the `Vocabulary` trait for one of your own |
| `semantics` | What layout and speech both read of the tree: which elements are annotations or draw nothing, and the values of the attributes of elementary math |
| `limits` | The bounds on untrusted input |
| `error` | `Error`, which is also at the root of the crate |

`Error`, `Style`, `Image`, `Node`, `Reading`, `GlyphRun` and the types of a layout's result can gain
cases and fields in a minor version. Match an `Error` with a wildcard arm, and make a `Style`, an
`Image` or a `Node` with its `new` and `with_` functions. The first three cases of `Error` are about
the markup. `Face::new` returns `Error::FontUnavailable` for bytes that are no font it can use, and
the C interface answers with the statuses of `Error::Internal` and `Error::ParserUnavailable`:

```rust
use math_motif::Error;
use math_motif::display::Color;
use math_motif::layout::{Image, Images, Style};
use math_motif::limits::Limit;
use math_motif::mathml::Node;

let images = Images::from([("icon.png".to_string(), Image::new(16.0, 12.0).with_italic_correction(1.0))]);
let red = Color::parse("red").unwrap();
let style = Style::new(12.0).with_color(red).with_images(&images).with_device_scale(2.0);
assert!(!style.display);

let identifier = Node::new("mi").with_text("x").with_attribute("mathvariant", "bold");
let formula = Node::new("math").with_children(vec![identifier]);
assert_eq!(formula.children[0].text, "x");

fn explain(error: &Error) -> &'static str {
    match error {
        Error::Unsupported(_) => "show the alternative text",
        Error::LimitExceeded(_) => "the formula is too large",
        Error::InvalidMarkup(_) => "the formula is not valid",
        // The font, the library or its build, and not the markup.
        Error::FontUnavailable | Error::Internal | Error::ParserUnavailable(_) => "a fault of the app",
        _ => "the formula cannot be shown",
    }
}
assert_eq!(explain(&Error::LimitExceeded(Limit::Depth)), "the formula is too large");
```

## Features

Every feature is on by default, and each adds something without taking anything away:

- `latex` and `mathml` read the two input formats.
- `encodings` decodes markup in legacy encodings.
- `system-fonts` finds the fonts of the operating system.
- `outline-ink` measures glyphs by the outlines in the font. Without it, a face needs a
  measurer from the host: `font::Face::from_bytes_with_ink`.

The `internals` feature opens parts of the engine to the crate's own tests. What it adds is
outside the API, and any version may change or remove it.

See the [source repository](https://github.com/vocaro/math-motif) for the platform
bindings, user guide, developer guide, and shared integration tests.

## License

Math Motif is MIT licensed. See [LICENSE](https://github.com/vocaro/math-motif/blob/main/src/core/LICENSE)
and the included [third-party notices](https://github.com/vocaro/math-motif/blob/main/src/core/licenses/THIRD_PARTY_NOTICES.md)
and license files.
