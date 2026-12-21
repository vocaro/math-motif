# Release notes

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
