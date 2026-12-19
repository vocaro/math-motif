# MathML Motif Rust core

The cross-platform core of MathML Motif, which the [Swift package](#the-swift-package) links.

It was ported from a layout engine written in Swift, which versions before 1.0.0 used.
"The Swift engine", here and in the source, is that one. What it drew and read is kept in
`tests/fixtures/core/swift-*`, which the tests compare with and nothing can record again.

## Font layer

`font` reads the OpenType MATH table with [read-fonts](https://github.com/googlefonts/fontations),
with this policy:

- Constants in ems, with Latin Modern–like fallbacks and implausible script percentages
  replaced.
- Italics corrections, top accent attachments, extended shapes, MathKernInfo and glyph
  constructions, with at most 64 variants and 32 parts.
- `VariationIndex` deltas from the GDEF 1.3 item variation store, at coordinates normalized
  with `fvar` and `avar` 1.0. read-fonts parses and evaluates the store; this crate adds the
  limits and refuses malformed stores and `avar` 2 as a whole.
- Device corrections only with a device scale (`layout::Style::device_scale`), converted back to design units at the actual
  size, with ppem rounded half up.
- Cambria Math's swapped minimum heights swapped back, as HarfBuzz does.

Two behaviors differ from the Swift reader on malformed fonts. A glyph construction or
italics-correction array cut short by the end of the table reads as missing, where Swift kept
the records before the cut. Variation deltas are summed in read-fonts' 16.16 fixed point,
where Swift used floating point.

### Faces

`font::Face` loads a font from its bytes with [skrifa](https://github.com/googlefonts/fontations):
character-to-glyph mapping, advances, vertical metrics, exact ink bounds from the outlines, and
the MATH table at the instance's variation settings. skrifa applies the variations to outlines
and metrics, `avar` 2 included; the MATH table's own coordinates still come from `fvar` and
`avar` 1.0. On Apple platforms the Swift wrapper finds installed fonts with CoreText and passes
their bytes; elsewhere the host passes them. skrifa reads no outlines from Apple's `hvgl` table, which
has PingFang's: for such a font, and for one of pictures, the host measures the ink (`Face::with_ink`).

`tests/face.rs` checks every face against CoreText's measurements in
`tests/fixtures/core/coretext-metrics.json`, for the project's test fonts and, when installed, the
system's STIX Two Math. Tests take STIX Two Math and STIX Two Text from the folder that
`MATHML_FONT_DIRECTORY` names when it is set, as on Linux, where `scripts/fetch-test-fonts.sh`
fetches release v2.13 b171: the same files as macOS 27's, byte for byte. It also checks every MATH record of STIX Two Math against fontTools's
([external validation](../../doc/external-validation.md#independently-decoded-font-data)). Regenerate the fixture on a Mac with
`qk admit --here -- swift tests/fixtures/core/coretext_metrics.swift > tests/fixtures/core/coretext-metrics.json`.

## Shaping

`text::shape` turns a token's text into positioned glyphs, as one CoreText line does for the
Swift engine. unicode-bidi resolves levels and visual runs, the text divides where the face or
script changes, and [harfrust](https://github.com/harfbuzz/harfrust) shapes each piece, at 64
times the font's units per em so that variations keep fractional advances. A `font::FontStack`
chooses each character's face: its own faces in order, then a `font::Fallback`.
`font::SystemFonts`, behind the default `system-fonts` feature, asks the operating system through
[fontique](https://github.com/linebender/parley). fontique is held at 0.13, the last release
that builds with Rust 1.95; it reads fonts with its own read-fonts 0.46 and is only handed bytes.
Where it knows no font for a character, as for mathematical alphanumerics, the math fonts in
`font/fallback.rs` are tried by name.

At script levels 1 and 2, Latin, Greek and common text shapes as the OpenType `math` script
with `ssty`. Math fonts register `ssty` there: STIX Two Math only there. CoreText shapes such
text as `latn`, so the Swift engine's `ssty` has no effect with STIX Two Math, and the Rust
core's scripts use the font's script forms where the Swift engine's don't.

Left-to-right letters that a directional override (U+202E) turns around are kerned by the pairs
that then stand side by side, as HarfBuzz does. CoreText kerns them by their logical pairs, so
such text can differ from the Swift engine's by a few hundredths of an em a pair, or about a
tenth for a pair such as “WA”.

HarfBuzz spaces text by the `trak` table of a font that has one and a `STAT`, such as PingFang, and
CoreText does not. harfrust has no switch for it, so it shapes with a copy of such a font without the
table.

`tests/shaping.rs` checks 22 cases against CoreText in `tests/fixtures/core/coretext-shaping.json`:
glyphs, positions and clusters of the case's own font, and that characters CoreText takes
from a fallback fall back here too. Regenerate the fixture on this Mac with
`qk admit --here -- swift tests/fixtures/core/coretext_shaping.swift > tests/fixtures/core/coretext-shaping.json`.
Without `--here`, [Queuekeeper](https://github.com/vocaro/queuekeeper) may run it on another Mac and mix
that Mac's status lines into its output.

## Parser

`mathml::parse` reads markup into a `mathml::Node` tree, as the Swift engine's
`MathMLNode.parse(xml:)` does. roxmltree reads the XML.

- **Encodings:** UTF-8, UTF-16 with a byte order mark or starting with `<`, or the
  ASCII-compatible encoding the XML declaration names. Malformed bytes are invalid markup. The
  encodings other than UTF-8 and UTF-16 are encoding_rs's, behind the default `encodings` feature;
  the Swift package leaves them out, and Foundation decodes those.
- **Entities:** only XML's predefined and numeric references. roxmltree refuses any document type
  declaration, in every encoding.
- **Tree:** namespaces are dropped, and text is kept only in tokens. A token's descendants add
  their text to it, but only its direct children are kept. An `mglyph` marks its place with
  U+FFFC; a typed U+FFFC is dropped.
- **Limits:** 4 MiB, 64 levels and 20,000 elements (`limits`). The tree is walked and dropped
  without recursion, so deep markup cannot exhaust the stack.

One difference from Swift: an `malignmark`'s `token_text_offset` counts UTF-8 bytes, where the
Swift engine counts UTF-16 units.

## Operator dictionary

`operator::entry(text, form)` gives an operator's spacing, properties and line-break class, as the
Swift engine's `OperatorDictionary` does. Its entries are MathML Core's, generated into
`src/operator/core.rs` (1,177 entries, from w3c/mathml-core's
`tables/operator-dictionary.html`). `src/operator/overlay.rs` adds by hand what Core leaves out:

- line-break classes where an operator's spacing does not imply the Swift engine's class
- accents
- 56 Swift entries Core lacks, such as `lim` and the combining accents
- inline-axis stretching for those accents

It also replaces three of Core's entries, where formulas looked worse with them: `:` is spaced as a relation, `\` as a
set difference, and a `|` between operands stretches.

`tests/operators.rs` compares every entry with the Swift table and lists each of the 37
differences with its reason. Most come from Core's spacing: products such as `×` get thin
spaces instead of medium ones, and a `|` between operands is spaced as a relation.

A product is still a binary operator (TeX's rule 5): the minus of `a × −b` is a sign, with no space.

That spacing suits {x | x > 0}, but not the absolute values of a row such as |x| + |y|. So where one
pair of brackets, or the row outside them, holds an even number of `|`, the bars open and close by
turns, unspaced (`pair_bars` in `layout/row.rs`). An odd number keeps the dictionary's spacing: in
{x | |x| < 1} written as one row, the bars of |x| are spaced too. A bar with its own `form`, `lspace`
or `rspace` is left as the author has it. Browsers that follow Core do not pair bars.

To regenerate, from the repository root, with a checkout of
[w3c/mathml-core](https://github.com/w3c/mathml-core):

```sh
python3 tools/rust/operator_dictionary.py generate PATH/TO/mathml-core
python3 tools/rust/math_variants.py PATH/TO/mathml-core
```

## Layout

`layout::layout(node, fonts, style)` lays a `mathml::Node` tree out into nested boxes of glyph
runs and rectangles, ported from the Swift engine. It covers:

- tokens (`mi`, `mn`, `mo`, `mtext`, `ms`) and `mspace`
- rows (`math`, `mrow`, `mstyle`, `mphantom`, `mfenced`, `semantics`, `maction`)
- inherited attributes: `displaystyle`, `scriptlevel`, `mathsize`, `mathcolor`, `mathvariant`, `dir`
- operator forms and spacing, TeX's rule for unary operators, and the thin space after a function
  name
- display-size large operators, `mathbackground`, and a result that covers its ink
- vertical stretching (`layout/stretch.rs`): fences, bars and arrows cover the rest of their row,
  within `minsize` and `maxsize`, by the MATH table's size variants and glyph assemblies, or
  drawn when the font has neither
- fractions and radicals (`layout/fraction.rs`): `mfrac` with `linethickness`, `numalign`,
  `denomalign` and `bevelled`, `msqrt` and `mroot`
- scripts (`layout/scripts.rs`): `msub`, `msup`, `msubsup` and `mmultiscripts` with the MATH
  table's cut-in kerns, and `munder`, `mover` and `munderover` with accents, movable limits and
  horizontal stretching to the widest child, again by variants, assemblies or a drawn bar,
  brace or arrow
- `mpadded` with relative values and pseudo-units, `menclose` with every notation the Swift engine
  draws, and `merror` (`layout/enclose.rs`)
- tables (`layout/table.rs`): `mtable`, `mtr` and `mlabeledtr` with row and column spans,
  `rowalign`, `columnalign`, `align`, spacing, lines, frame, labels on either side,
  `columnwidth`, `width`, `equalrows` and `equalcolumns`, and cells that are stretchy operators
  stretched to cover their row or column
- alignment groups in tables (`layout/align.rs`): `maligngroup`, `malignmark` in rows and tokens,
  `groupalign` on the table, its rows, cells and groups and on `mstyle`, `decimalpoint` and
  `alignmentscope`, with groups that break across rows aligned as broken
- elementary math (`layout/stack.rs`): `mstack` with `msgroup`, `msrow`, `mscarries`, `mscarry` and
  `msline`, their columns, positions, carries, crossouts and rules, and `mlongdiv` in its ten
  `longdivstyle`s. A number takes a column for each grapheme cluster, found with
  [unicode-segmentation](https://github.com/unicode-rs/unicode-segmentation)

`layout::lines(node, fonts, style, maximum_width, first_row_maximum_width)` breaks a formula into
rows (`layout/lines.rs`, `layout/paragraph.rs`, ported from the Swift engine's `LineBreaking`):

- breaks at operators, relations sooner than sums and sums sooner than products, an outer level
  sooner than an inner, with no break beside a sign, a fence, a script or a function application
- `linebreak` (`newline`, `nobreak`, `goodbreak`, `badbreak`) on `mo`, `mspace` and `mstyle`,
  `linebreakstyle` and `infixlinebreakstyle` (`before`, `after`, `duplicate`), `linebreakmultchar`
  and `lineleading`
- `indentalign`, `indentshift` and their `first` and `last` forms, and `indenttarget` with
  `indentalign="id"`; a display formula indents rows after its first by an em
- `mtext` breaking between words, only at U+0020 spaces. The words of left-to-right text are cut
  from the whole of it shaped. Text with anything that runs right to left (`layout/logical.rs`)
  breaks in logical order, and each row is shaped from its part of the text with the levels the
  whole paragraph gives it, in its own visual order. Trying rows shapes text over and over, so
  one layout pass may spend `limits::TEXT_WORK` on it, the Swift engine's bound: an `mtext` of
  2,000 short Hebrew words that must break is refused as `LimitExceeded`
- a row base of a script, which breaks with its scripts held to it
- a row with a background, `mpadded` and `merror` content, and the row base of an under- or
  overscript, each rebuilt around the part of its content on each row, a stretchy annotation
  stretched to that part
- a bracket pair that ends up on one row, sized to that row
- wrapping (`layout/wrap.rs`): a fraction's parts, a radicand, enclosed content and table cells
  too wide for the line stack into rows inside them, and a row of the other direction is broken
  before it becomes one unit. The formula is laid out again until what wraps leaves room for what
  stands beside it: narrower where a row still overflows, each part with its own width when one
  shared width cannot choose which should wrap, and wider again where it wrapped further than
  the line asked. A `fit` column fills the line, and a percentage table `width` is relative to it
- `maxwidth` on `math`, and the width of the widest unit that cannot break

An operator that is a script, any child of a scripted element after the base, takes postfix
form, as MathML Core says. Its spacing and accent flags come from the postfix entry: `^` and `_`
are infix operators but postfix accents.

An `mglyph` (`layout/image.rs`) is an image among a token's text. The host gives `Style::images`
the size of each by its `src`, in points, with its italic correction, accent position and stretch
direction if it has them; the display list says where to draw it. `Images` is a map, so a host
looks its images up before layout, where the Swift engine asks a closure during it. Without an
image, MathML 2's `fontfamily` and `index` give a glyph of a named font, from the stack's faces or
`Fallback::face_named`, and otherwise the `alt` text is drawn. `SystemFonts` finds fonts by family
name only, where CoreText also knows their PostScript and full names. An `mo` with an image
stretches or grows, whole, only when its own attributes say so. An `alt` on a background is not
kerned with the text beside it; CoreText kerns it where the text is not plain left-to-right words.

Any element that is not MathML's is `Error::Unsupported`.

`Style::script_forms`, on by default, shapes text at script levels with the font's `ssty` forms
(see Shaping). The Swift engine never gets them from STIX Two Math, so the comparison with it
turns them off.

`length` parses MathML lengths, `display::Color::parse` MathML colors, and `variant` applies
`mathvariant`. The variant mappings are MathML Core's, generated into `src/variant/core.rs` by
`tools/rust/math_variants.py`. They include the Arabic mathematical alphabet, which the Swift
engine leaves unchanged (decision 6), and bold digamma.

`tests/layout.rs` compares 656 formulas with the Swift engine, among them 43 broken into rows, 19
wrapped, 60 with alignment groups, 148 of elementary math, 96 with an `mglyph`, 109 of text that
runs right to left, most in the repository's Hebrew and Arabic test font, and 18 from differences
the comparison below found: each formula's width, ascent and descent within 0.01 point, those of each row, the width of its widest unit that cannot break, and
the position of each element marked with a red or blue `mathbackground`, or of the rules and
strokes of the color a case names in `strokes`. The cases avoid the operators whose spacing
changed with Core's dictionary.
Layout recurses once for each level of markup, up to `limits::DEPTH`. Where a thread has little stack
left, [stacker](https://github.com/rust-lang/stacker) continues it on a stack of its own, so the
result does not depend on the thread. The Swift engine refuses such a formula as `limitExceeded`.

### Comparison with the Swift engine

Before the Swift engine was removed, every formula that the package's test suite lays out was recorded
from it and compared with this core: errors, sizes, rows and everything drawn. The Swift engine had
this crate's operator dictionary for that, so that Core's spacing hid no other difference. On macOS
27.2.1, 22,421 of 22,731 layouts matched with plain letters for emoji, ideographs and private-use
characters, and 14,915 of 15,360 with those characters, to 0.02 point and 1/2000 of the distance from
the origin. The others were reviewed, and are accepted for these reasons:

| Difference | Reason |
| --- | --- |
| Emoji, in about 300 formulas: advances, ink, and what follows from them | CoreText gives Apple Color Emoji advances and ink that depend on the size (19 points wide at size 14). This crate uses the font's own. |
| Another fallback font for the same character (PingFang or STHeiti, `⋯`) | CoreText chooses a font for a whole string, the comparison for one character. |
| White space at the edges of right-to-left text in an `mtext` | Placed by UAX #9's rule L1. CoreText starts the visible glyphs at the line's edge. |
| Kerning of letters that U+202E reverses | See Shaping. |
| `∫` in right-to-left Helvetica | HarfBuzz applies the font's `rtlm` mirroring and CoreText does not. |
| An `alt` on a background that covers several words: a rectangle for each word | They cover the same area. |
| `^`, `_`, `~` and combining accents between operands | Core's dictionary has infix forms for them, and the Swift engine had none. |
| `mathsize` near zero | CoreText rounds font sizes to 1/64 point, here to none. |
| A glyph's ink 1/1000 em deeper | CoreText rounds ink out to whole font units. This crate uses the outline's exact bounds. |
| Letters before U+200B: an accent drawn as a glyph of its own, kerning up to 0.05 em different | CoreText shapes text beside a zero-width space differently, in 213 of the 310 with plain letters. HarfBuzz shapes it as it does elsewhere. |
| The box for noncharacters and private-use characters | CoreText takes it from LastResort, this crate from the math font. |
| Kerning in a text of 12,500 letters | CoreText stops kerning a text that long. |
| `mstack` in the bidirectional test font | The height of a row is that of `0`–`9`, some of which that font takes from a fallback. |
| Nine trees 31 to 64 levels deep that only Swift refuses | They were laid out on small stacks, as above. |

## Speech

`speech::read(node, locale, catalog)` reads a formula aloud, as the Swift engine's
`accessibilityDescription(locale:vocabularies:)` does: in English, French, German, Spanish, Italian or
British English, with the wording and rules of [doc/speech.md](../../doc/speech.md). The reading is in one
`Reading::language` throughout, for a host to choose a voice by.

- **A host's vocabulary** implements the `speech::Vocabulary` trait and goes into a `speech::Catalog`
  for the calls that use it, under the [extension contract](../../doc/speech-locales.md). A trait object
  stands where Swift has a type. One difference: `primed` and `carries` have defaults, made of the
  vocabulary's own words, so a host need not write them. There is no counterpart of
  `MathRegionalVocabulary`; a vocabulary may call the built-in ones.
- **Locales** are BCP 47 tags, or POSIX or ICU identifiers. A three-letter language code becomes the
  two-letter one where Foundation's does. Grandfathered tags such as `i-klingon` are English.
  `en-Latn-GB` selects `en`, as the contract says; the Swift engine selects `en-GB`, because
  Foundation drops the script before the engine sees it.
- **Bounds** are layout's, and what is past one is left out. Where a thread has little stack, the
  reading continues on one of its own, as layout does; the Swift engine leaves the rest out.
- **Digits** in a stack are named in every script, by Unicode's Numeric_Value (`speech/numbers.rs`).
- **Large operators** are those of this crate's operator dictionary.

`tests/speech.rs` compares the readings of 730 formulas in all six vocabularies with the Swift
engine's: those of its speech tests, and more so that every word is read. On
macOS 27.2.1 all 5,044 formulas recorded from the whole suite read the same in every vocabulary.

## Display list

`display::DisplayList` is what a layout draws, in points with y up: glyph runs naming their face,
filled rectangles, stroked or filled paths, dashed paths and image placeholders, nested in
offset groups as boxes are in the engine. `geometry` holds the points, rectangles, transforms
and paths; rounded rectangles, ellipses and arcs become cubic Béziers, so any renderer can draw
them.

## C interface

[`capi`](../capi/README.md) is the crate to call this one from C, and so from Swift, Kotlin and the rest:
a static and a dynamic library with the header `capi/include/mathml_motif.h`.

## The Swift package

The Swift package lays out, parses and reads with this core, through the C interface. It links
`CMathMLMotif.xcframework`. A release carries it built, and `Package.swift` names the archive by its
address and checksum. In a checkout, build it into `src/bindings/apple/generated`, which Git ignores, and the package uses
that copy instead:

```sh
scripts/build-rust-core.sh --setup   # once: Rust's version and targets, and the crates
scripts/build-rust-core.sh           # after a clone, and after a change to the core
```

It builds for Apple silicon Macs, the iOS simulator and devices, and leaves a core alone that is built
from the same sources. `--check` says whether it is; the repository's Git hooks run that after a
checkout, merge or rebase, and warn.

The wrapper is `src/bindings/apple/Sources/MathMLMotif/RustCore`. It copies the tree into the core, finds the fonts with
CoreText, the math font's fallbacks among them, and turns the core's commands into the boxes that the
package draws.

### Releases

`scripts/package-release.sh VERSION` builds the core for all three platforms from committed sources,
archives it as `src/target/release/CMathMLMotif.xcframework.zip`, and writes the archive's address and
checksum into `Package.swift`. Commit that, tag the commit `vVERSION`, such as `v1.0.0`, and attach the archive to the
GitHub release of the tag.

### In an app

An app adds the package by its address and gets the released core. To try a change to the library in an
app, add a checkout of it as a local package, with the core built there; where another package pins
MathMLMotif by its address, the app's dependency on the checkout takes its place, because both are named
`MathMLMotif`, and SwiftPM warns of the two.

### Size and memory

Measured on an arm64 Mac on 2026-12-16, before the Swift engine was removed: a program that lays out,
draws and reads five formulas, stripped, with both engines where it has the core.

| Build | App | Memory after 1,000 layouts | One layout |
| --- | ---: | ---: | ---: |
| Swift engine alone | 1.2 MB | 6.0 MB | 0.09 ms |
| With the core at Cargo's defaults | 6.7 MB | 6.9 MB | 0.10 ms |
| With the core as it is built now | 3.6 MB | 6.9 MB | 0.10 ms |

`[profile.release]` builds for size with link-time optimization. That also removes what the core does not
use, which the linker of an app cannot: `scripts/build-rust-core.sh` makes one object of the core to hide
its names. `opt-level = "z"` saves another 0.5 MB and takes almost twice the time.

Apple's frameworks do what they can in the core's place: CoreText finds the fonts, CoreGraphics draws, and
Foundation decodes encodings other than Unicode's. Shaping and measuring glyphs stay in the core, since
CoreText does not apply STIX Two Math's script forms. On other platforms, the same could be done with their
own font and text services.

In a tree that a host builds, one list of children may be under many parents. The core has every
element apart, so the wrapper hands over at most four times the node bound, and refuses to lay out more.

## The Android and Windows packages

Both are built on the C interface as the Swift package is, with the core built without its search of
the system's fonts and its encoding tables, and each system doing what it can in the core's place.

- **Android** ([guide](../../doc/android.md)): a Kotlin library in `src/bindings/android/`, with a JNI layer in C that
  `scripts/build-android.sh` links with the core into `libmathml_motif.so`. Kotlin asks Android for
  fonts, encodings and the ink of pictures, and draws on a `Canvas`.
- **Windows** ([guide](../../doc/windows.md)): the crate in `src/bindings/windows/` here is the library apps load,
  `mathml_motif_windows.dll`: the C interface and, in Rust on Microsoft's `windows` crate, DirectWrite
  for fonts and Direct2D for drawing. A C++ header and a C# library in the repository's `src/bindings/windows/` call
  it. On other systems the crate is the C interface alone, which those packages' tests run on.

stacker does not know where the stack of an Android thread ends, nor of one on iOS, tvOS, watchOS or
visionOS, and without that it goes on with a stack of its own at once, for every formula: 2 MB mapped
and unmapped each time. So on Android and on Apple's systems `limits::with_stack` asks for the thread's
own stack first, and stacker takes over only when less than 256 KB of it is left. ART refuses a call
into Java from a stack that is not the thread's, so the JNI layer makes a call from any other stack on
a thread of its own.

## Building and testing

Run the tests through Queuekeeper from the checkout root:

```sh
qk run rust
qk run gate-rust-core
```

The second is the gate's lane for the same tests, with the one Rust version that
`scripts/build-rust-core.sh` names; the gate's other lanes test the whole package on the core they build.
Both need [rustup](https://rustup.rs).
