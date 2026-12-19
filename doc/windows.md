# Windows

Windows apps load one native library, `mathml_motif_windows.dll`, and use it from C++ or from C#. It
is the core with its [C interface](../src/capi/README.md) and, beside that, what Windows does in the
core's place ([`src/bindings/windows/native`](../src/bindings/windows/native)): DirectWrite finds the math font and the fonts to fall
back to, Windows decodes markup in encodings that are not Unicode's, and Direct2D draws. It needs
Windows 10.

| Package | Where | What it is |
| --- | --- | --- |
| C++ | [`src/bindings/windows/cpp`](../src/bindings/windows/cpp) | One header, `mathml_motif.hpp`, for C++17: namespace `mathml_motif` |
| C# | [`src/bindings/windows/dotnet`](../src/bindings/windows/dotnet) | A class library for .NET 10: namespace `MathMLMotif` |

Both are thin: they hold the tree, the style and the layout's size, and call the library for the rest.
Lengths are in Direct2D's units, device-independent pixels, and y grows downward, as it does there:
a row's origin is positive below the first row's baseline. The Swift package's y grows upward, as
CoreGraphics's does.

## Installation

Select the Windows x64 or ARM64 SDK ZIP from a [GitHub release](https://github.com/vocaro/mathml-motif/releases)
that includes Windows artifacts. For C++, add the archive's `include/` directory to the compiler's
include path, link `lib/mathml_motif_windows.dll.lib`, and put `bin/mathml_motif_windows.dll` beside
the executable.

For C#, download the `MathMLMotif` NuGet package (`.nupkg`) from the same release into a local
package directory, and add it to the project using that directory as a NuGet source:

```sh
dotnet add package MathMLMotif --source /path/to/packages
```

The NuGet package carries native x64 and ARM64 DLLs and selects the correct one for the application's
runtime. For older releases and development builds, [build from a checkout](#building-and-testing).

## C++

```cpp
#include "mathml_motif.hpp"

namespace mm = mathml_motif;

mm::Node formula = mm::Node::parse(R"(<math display="block"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>)");
mm::Style style;
style.font_size = 28;
style.is_display = true;
mm::Layout layout(formula, style);

// Between the render target's BeginDraw and EndDraw: the first row's baseline starts at (x, y).
layout.draw(render_target, 0, layout.ascent());

mm::Reading reading = mm::read(formula, "en-GB");
```

- Text is UTF-8 in `std::string`, and so a `Node`'s `token_text_offset` counts bytes of UTF-8, the
  core's own unit, where Swift, Kotlin and C# count UTF-16.
- Parsing and layout throw a `LayoutError`: `Unsupported`, `LimitExceeded` or `InvalidMarkup`. A
  drawing call that Direct2D fails throws `std::system_error`.
- A `Layout` is immutable and cheap to copy; several threads may use one.
- `and`, `or`, `not` and `union` are words of C++, so those of a vocabulary are
  `Word::logical_and`, `logical_or`, `logical_not` and `set_union`.

The SDK archive contains all required headers. From a checkout, add `src/capi/include` and
`src/bindings/windows/native/include` to the include path and link `mathml_motif_windows.dll.lib`.

## C#

```csharp
using MathMLMotif;

MathMLNode formula = MathMLNode.Parse("<math display=\"block\"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>"u8);
using var layout = new MathLayout(formula, new MathStyle(28) { IsDisplay = true });

// Into an ID2D1RenderTarget, between its BeginDraw and EndDraw.
layout.Draw(renderTarget, 0, layout.Ascent);

// Or into pixels, for a host that has no render target: WPF, Windows Forms, a file.
byte[] pixels = layout.Render(width, height, x: 0, y: layout.Ascent, scale: 2, MathColor.White);

MathReading reading = formula.GetAccessibilityDescription(CultureInfo.CurrentUICulture);
```

- A `MathLayout` holds the library's layout and is disposable.
- Parsing and layout throw a `MathLayoutException`: `Unsupported`, `LimitExceeded` or `InvalidMarkup`.
- `Render` gives rows from the top of four bytes a pixel: blue, green, red and alpha, with the colors
  multiplied by the alpha.

## Fonts

A style names an installed font by its PostScript name (`font_name`, `FontName`), with variation
settings as [the font guide](fonts.md) describes, or a font file that need not be installed
(`font_file`, `FontFile`). Without either, the math font is the first installed of STIX Two Math,
Latin Modern Math and Cambria Math, which Windows comes with. Characters it lacks take the font that
DirectWrite falls back to for them.

## Images

An image for an `mglyph` is pixels: blue, green, red and alpha, with the colors multiplied by the
alpha, or one byte of alpha for a mask that is filled with its token's color. Its size and metrics
are those [the image guide](images.md) describes.

## Spoken readings

Readings are the core's, as [the speech guide](speech.md) describes, in the vocabulary for a BCP 47
tag or a `CultureInfo`. A host's vocabulary has the core's own shape, as on
[Android](android.md#spoken-readings): its words by `Word`, and one `compose` for every `Phrase`.

## What Windows does in the core's place

| Work | Windows |
| --- | --- |
| Finding the math font by name | DirectWrite's font set, by PostScript name |
| Finding the fonts to fall back to | `IDWriteFontFallback::MapCharacters` |
| Reading a font's bytes | The font file's own stream, where DirectWrite has it mapped |
| Measuring glyph ink | `IDWriteFontFace::GetDesignGlyphMetrics` |
| Markup in encodings other than Unicode's | The registry's character sets and `MultiByteToWideChar` |
| XML parsing | XmlLite |
| Optional bidirectional analysis and grapheme segmentation | ICU on Windows 10 version 1903 or newer |
| Drawing | `ID2D1RenderTarget`: glyph runs, with a color font's layers, geometries and bitmaps |

Shaping and mathematics-specific metrics stay in the core. The native and Rust ink backends passed
the platform's package tests and the shared geometry comparisons.

The layer is written in Rust, with Microsoft's `windows` crate for the calls, so that it builds with the
core into the one library and is checked by the compiler against the same declarations wherever it is
built. `src/bindings/windows/native/include/mathml_motif_windows.h` declares it for C.

## Building and testing

On Windows, with the Rust that `scripts/build-rust-core.sh` names:

```sh
scripts/build-windows.sh
cargo test --manifest-path src/Cargo.toml --package mathml-motif-windows
```

`scripts/build-windows.sh` is the release build using the pinned Rust toolchain. Set
`MATHML_MOTIF_ENCODINGS=rust` to select the Rust decoder, or pass `--features rust-encodings`
to the Cargo build directly. Set `MATHML_MOTIF_GRAPHEMES=native` to select Windows ICU grapheme
segmentation, or `MATHML_MOTIF_BIDI=native` for ICU bidi analysis, on Windows 10 version 1903 or newer.
`MATHML_MOTIF_INK=rust` selects Rust outline measurement in place of the default DirectWrite ink bounds.
`MATHML_MOTIF_XML=rust` overrides the default XmlLite parser. Direct Cargo builds enable the Rust
core backends by default, and `scripts/build-windows.sh` selects the application defaults.
See [native backends](native-backends.md).

The library and its import library are in `src/target/release`. The C++ tests build with CMake, and
the C# tests are a program of their own:

```sh
cmake -S src/bindings/windows/cpp -B src/target/windows-cpp -DMATHML_MOTIF_LIBRARY_DIR=src/target/release
cmake --build src/target/windows-cpp --config Release
ctest --test-dir src/target/windows-cpp --build-config Release --output-on-failure
dotnet run --project src/bindings/windows/dotnet/MathMLMotif.Tests
```

On other systems the library is the C interface alone, and the same commands run the tests of both
packages that need no font of the system's and draw nothing: parsing, layout in the test fonts, and
the core's speech fixture. What DirectWrite and Direct2D do is tested on Windows alone, by GitHub's
runners ([the workflow](../.github/workflows/windows.yml)).

[Documentation index](../README.md#documentation)
