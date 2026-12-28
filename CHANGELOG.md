# Release notes

## 3.0.0

- Reads an XML declaration's `encoding` in the core for every platform, so a malformed declaration gets the same answer everywhere. An encoding name is 1 to 64 ASCII letters, digits and `-`, `_`, `.` or `:`, and any other is invalid markup with the reason "encoding". The 4 MiB bound is on the document's bytes alone. Adds `mathml::parse_with_decoder` in Rust and `mml_node_parse_with_decoder` in C for a host that decodes legacy encodings itself.
- Places the marks of a token in time that grows with its text in the Android and .NET packages, where a token with many `malignmark` children took time that grew with the square of its length.
- The C++ header trims all white space around an `annotation`'s `encoding`, as the other packages do, and the Android package replaces an unpaired surrogate in a tree an app builds with U+FFFD.
- Reads the `alt` of an `mglyph` outside a token as one inside a token is read: without U+FFFC, and with white space collapsed.
- The Android and .NET packages refuse a native library whose words and phrases differ from their own, and the Android package names a native method whose signature does not match. The Android package's tree and layout bytes carry a version, and it refuses bytes it does not know.
- The C interface states its number, `MML_ABI_VERSION`, which is 8, and each package refuses a library with another. It adds `mml_word_count`, `mml_phrase_count` and `mml_node_child_token_text_offsets_utf16`.
- In the Rust crate, renames `speech::WordId` to `speech::Word` and the text type `speech::Word` to `speech::Spoken`. Rust code that names them changes; the Swift, Kotlin, C++ and C# APIs are as they were.
- In the Rust crate, `layout::layout` and `layout::lines` return a `display::DisplayList`: the size of the layout, its rows, each a `display::Row` with what it draws and where its marked elements are, and its faces. `layout::MathBox`, `Formula`, `Lines` and `Line`, and `display::Items` and `display::frames`, are no longer public, and `layout::PlacedElement` is `display::PlacedElement`.
- The Rust crate's `Error`, `layout::Style`, `layout::Image`, `mathml::Node`, `speech::Reading`, `display::GlyphRun` and `display::Item` are `#[non_exhaustive]`: match an `Error` or an `Item` with a wildcard arm, and make the others with their `new` and `with_` functions. `font::Tag` names a variation axis in place of the type of `read-fonts`.
- The Rust crate no longer has the modules `operator`, `text`, `variant` and `length`, the types that read a font's MATH table, `Face::math_table`, `Face::normalized_location`, `font::face::MAX_VARIATIONS`, `geometry::Extent`, `mathml::TOKENS`, `mathml::decode_markup` and `mathml::decode_markup_with_decoder`. The items of `font` are at `font` alone, and `layout::TEXT_LENGTH` is `limits::TEXT_LENGTH`.
- Gives an `mphantom` the room of its visible content wherever it is in a root's index, a script, a base or a part of a slanted fraction. At the end of a longer index it got none, and the space it stands for ran over the root.
- Bounds more of what a document and a font can ask for. An XML document has at most 100,000 nodes, 200,000 attributes, 256 of them on one element, and a bounded number of namespace declarations, all checked before its tree is built. A formula lays out at most 1,000,000 elements again to fit nested tables and stretched operators. A font with overlapping tables that would take more memory than its file is refused as unavailable. See [Bounds and limitations](doc/user-guide.md#bounds-and-limitations).
- Draws `menclose` with `top` or `bottom` alone as the bar of `mover` or `munder`, lighter and closer to the content, without padding, and repeated on each row where the content wraps. With other notations, a `top` or `bottom` line stops short of an end where no upright side meets it, so that the lines of neighbors stay apart.
- Draws italic digits, which Unicode does not have, by slanting the math font's digits, and bold-italic digits by slanting its bold ones. Letters without an italic form, such as é, are slanted too where a style asks for italics. See [Italic digits](doc/user-guide.md#italic-digits).
- Releases a deep layout without recursion, so a thread with a very short stack can release it.
- An operator that `linebreakstyle="duplicate"` repeats on the next line, or the sign that `linebreakmultchar` shows for it, has the `mathbackground`, padding and frame of every element that holds it, and none of an element that starts after it. The repeated operator lost those of an element that ended with it, and took those of an element that came next.
- Documents every public item of the Rust crate.
- The Swift package's built-in vocabulary types read their words and phrases from the core, through the new `MathBuiltInVocabulary`, and the core alone decides whether a vocabulary is complete. Every package leaves out a vocabulary with an empty ordinal. `EnglishUnitedKingdomVocabulary` is no longer a `MathRegionalVocabulary`, and the lookups by character of `MathSymbols`, `MathAccents` and `MathSpatialWords` are gone.
- The Android package no longer has a library for the 32-bit `x86` ABI. It has `arm64-v8a`, `armeabi-v7a` and `x86_64`.
- In the Android package, an exception from a host's vocabulary reaches the caller of the reading, where the phrase was left out without a trace. `MathVocabularyCatalog` is `Closeable`, a catalog that is not closed is freed soon after it is collected, and a vocabulary that refers to its own catalog no longer keeps both in memory.
- The Swift package declares only its library: the validation tool `MathMLExternalRender` is a package of its own in the repository, so an app that depends on Math Motif no longer resolves it.
- Every platform segments grapheme clusters and resolves bidirectional text with the core's own Unicode tables, so a formula's text is divided and ordered the same whatever the version of the system. Android used ICU for bidirectional text. The Android library is 36 to 46 KB larger for each ABI. Removes the build variables `MATH_MOTIF_GRAPHEMES` and `MATH_MOTIF_BIDI`, and `MML_FEATURE_NATIVE_GRAPHEMES` and `MML_FEATURE_NATIVE_BIDI` in C.
- Reads MathML with the core's own XML parser on every platform, so a malformed document is refused with the same reason everywhere. Apple used libxml2 and Windows used XmlLite. The Apple archives are 65 KB larger and the Windows libraries 44 to 50 KB, and the Swift package links no libxml2. Removes the build variable `MATH_MOTIF_XML` and `MML_FEATURE_NATIVE_XML` in C. The Cargo feature `mathml` has the parser, in place of `rust-xml` and `native-xml`.
- The Cargo features are additive, so `--all-features` builds the whole crate and features that several crates ask for do not conflict. The default feature `outline-ink` measures glyphs by the outlines in the font, and a build without it takes the ink from the host, in place of the feature `native-ink`. In C, `MML_FEATURE_OUTLINE_INK` replaces `MML_FEATURE_NATIVE_INK`, with the opposite meaning.
- A font that cannot be used, a defect in the library and a build without the parser for the input are errors of their own, where each was reported as invalid or unsupported markup: `fontUnavailable`, `internalError` and `parserUnavailable` of `MathLayoutError` in Swift, `FontUnavailable`, `Internal` and `ParserUnavailable` of `MathLayoutException` in Kotlin and C#, `FontUnavailable`, `InternalError` and `ParserUnavailable` in C++, and `Error::FontUnavailable`, `Error::Internal` and `Error::ParserUnavailable` in Rust. In C, `MMLStatus` gains `MML_STATUS_FONT_UNAVAILABLE`, which `mml_layout_new` returns without fonts, and `MML_STATUS_PARSER_UNAVAILABLE`. In Rust, `Face::new`, `Face::from_bytes` and `Face::from_bytes_with_ink` return a `Result`, and refuse a font with 0 units per em.
- In LaTeX input, `\dots` is centered beside an operator, as in `a+\dots+b` and `1+2+\dots`, and beside a parenthesis, as in `(1-x)\dots(1-x^n)`, and on the baseline elsewhere, as in `a,\dots,b`. See [LaTeX input](doc/user-guide.md#latex-input).
- Places three dots between two factors, as in `dx_1\dots dx_n`, as far from the ink before them as from the ink after them. They looked too close to what follows a subscript. See [Operator spacing](doc/user-guide.md#operator-spacing-and-stretching).
- Stretches the font's longest hat, tilde, caron or breve over a base that is wider still, so that `\widetilde{a+b+c+d+e+f}` has a tilde over all of it. Each was in the middle of such a base.
- A `scriptsizemultiplier` makes scripts and carries as small as it asks, down to 8 points or `scriptminsize`, where they stopped at 0.6 of the formula's size. Formulas without the attribute are laid out as before. See [script sizes](doc/user-guide.md#script-sizes).
- Table cells with alignment groups break into the widest lines that fit once their groups line up. They no longer fall back to one term on each line, or take more lines in more room, where such lines fit. See [Minimum width of grouped cells](doc/user-guide.md#minimum-width-of-grouped-cells).
- Table cells with alignment groups break into the widest lines that fit once their groups line up. They no longer fall back to one term on each line, or take more lines in more room, where such lines fit. Every line of a broken group aligns by itself, so that with `groupalign="{right left}"` a continued line starts under the relation; the lines moved together as one block before. See [Wrapping and spans](doc/user-guide.md#wrapping-and-spans) and [Minimum width of grouped cells](doc/user-guide.md#minimum-width-of-grouped-cells).
- Table cells with alignment groups break into the widest lines that fit once their groups line up. They no longer fall back to one term on each line, or take more lines in more room, where such lines fit. A cell whose groups fit unbroken beside those of the cells that break stays on one line. Every line of a broken group aligns by itself, so that with `groupalign="{right left}"` a continued line starts under the relation; the lines moved together as one block before. See [Wrapping and spans](doc/user-guide.md#wrapping-and-spans) and [Minimum width of grouped cells](doc/user-guide.md#minimum-width-of-grouped-cells).
- A formula past a bound says which: `MathLayoutError.limitExceeded` has a `MathLimit` in Swift, as the `LimitExceeded` errors have in Kotlin and C#, and a `Limit` in C++ and Rust. In C, the detail of `MML_STATUS_LIMIT_EXCEEDED` is the name of the bound, and `mml_tree_exceeded`, which names the bound a host's tree is past, replaces `mml_tree_is_whole`.
- A reading that leaves out what is past a bound says so and which bound: `exceededLimit` of `MathReading` in Swift, Kotlin and C# (`ExceededLimit`), `Reading::exceeded_limit` in C++ and Rust, and a last parameter of `mml_node_read` in C.
- An exception from a vocabulary's `compose` in C++ and C# ends the reading and reaches its caller, as in Kotlin. It no longer leaves its phrase out of the reading.
- `math_motif.hpp` includes no header of Windows, defines no `NOMINMAX` and compiles before or after `<windows.h>` and `<gdiplus.h>`. A program that relied on it for `<d2d1.h>`, `<windows.h>` or `NOMINMAX` adds its own. `VocabularyCatalog::native()` is private.

## 2.0.1

- Corrects superscript and subscript placement on integrals and other large operators, using the math font’s italic correction and kerning.
- Supports iOS and iPadOS 17 and macOS 14 or later with Swift 6.2.
- Publishes the Android package and optional STIX font package under the `com.vocaro` Maven namespace and the Rust core as `math-motif` on crates.io.

## 2.0.0

- Renames MathML Motif to Math Motif, including its repository, language packages, modules, native libraries, headers and build-option prefix. See the [migration guide](doc/user-guide.md#upgrading-to-math-motif-20).
- Parses LaTeX math as well as presentation MathML, using the same native rendering and speech APIs. Both parsers are enabled by default and can be selected independently at build time.

## 1.1.0 — 2026-12-19

- Adds an Android package in Kotlin (`src/bindings/android/`), for Android 12 and later: the Swift package's parsing, layout, images and spoken readings, drawn into any `android.graphics.Canvas`. Android finds the fonts to fall back to, decodes encodings and draws; an app can also supply its own math font.
- Adds a library for Windows apps (`src/bindings/windows/native`) with a C++ header and a C# class library on it (`src/bindings/windows/`): DirectWrite finds the fonts, and Direct2D draws into a render target or into pixels.
- On Android the core stays on a thread's own stack while it has room, where it left it for every formula.
- Application builds select native legacy decoding on all platforms, ICU bidi analysis on Android, and native XML parsing and glyph ink measurement on Apple and Windows. The Rust configurations remain available through independent build-time overrides. See the [native backend measurements](doc/performance.md#backend-comparisons).
- New releases include an Android AAR archive, Windows SDK archives for x64 and ARM64, and a .NET NuGet package containing both Windows native libraries, alongside the Apple XCFramework.
- Organizes the shared Rust engine and C interface under `src/`, platform packages under `src/bindings/`, and shared test fixtures under `tests/fixtures/`.
- Consolidates platform installation and usage into the [user guide](doc/user-guide.md), implementation and build instructions into the [developer guide](doc/developer-guide.md), and benchmark results into the [performance reference](doc/performance.md). Generates the NuGet README from the Windows section of the user guide.

## 1.0.0 — 2026-12-17

MathML Motif was developed privately as MathMLLayout before its first public release.

- Typesets presentation MathML in native iOS, iPadOS and macOS apps and draws it into any `CGContext`, using the system's STIX Two Math font and CoreText for glyph drawing.
- Layout, parsing and speech are done by a cross-platform core written in Rust, which the Swift package links; the API is Swift, and an app needs no Rust toolchain.
- Parses MathML with `MathMLNode.parse(xml:)` and builds immutable, thread-safe `MathLayout` values that can be prepared on any thread.
- Lays out fractions, radicals, scripts and multiscripts, limits, stretchy operators and fences, accents, tables, and MathML 3 elementary math (stacks, carries, long division).
- Uses the font's OpenType MATH table, including its variants, assemblies, italic corrections and kerning, with the adjustments of variable fonts.
- Breaks long formulas into lines at a given width and offers individual rows for inline placement.
- Supports right-to-left layout: inherited direction, mixed-direction token shaping with bidi wrapping, and local overrides.
- Draws host-supplied images for `mglyph`.
- Produces spoken readings in English, French, German, Spanish and Italian, with a regional extension for British English and a contract for adding vocabularies of your own.
- Takes untrusted input: bounded depth, node count, text, dimensions, drawing items, table work and line-breaking work, with documented limits and no external entity loading.
- Is checked against a pinned subset of the web-platform-tests MathML suite, independently decoded font tables, a bundled corpus of textbook and speech-test formulas, and a Chromium reference.
- Includes attribution for the MathCAT and Speech Rule Engine material that the speech wording adapts, and a wording audit that records its sources and what native speakers still need to review.
- Is licensed under the MIT License.
- Is built and tested with `swift test` and `cargo test`, and a release gate that maintainers run through Queuekeeper.
