# Shared layout regressions

`shared-layout.tsv` holds named cases drawn from the Apple table, line-breaking,
RTL, script, legacy glyph, image, variation and enclosure suites. The same cases run through the
core's layout and the public layouts on Apple, Android and Windows. Fields are the case ID, font file
(from `../fonts`), optional weight-axis value, maximum width and first row maximum width (`-` means omitted),
MathML, and the reference geometry. At 20 units, the reference geometry comprises
width, ascent, descent, axis height and widest unbreakable width, followed by the
five metrics of each row (origin x, origin y downward, width, ascent and descent).
The provider resolves `shared-icon` to a black 8 × 4 pixel image at unit scale, with horizontal stretching, italic correction 2 and accent attachment 4. All other sources fall back to their `alt` text.
Rows are separated by semicolons; metrics by commas. The reference was measured
through the portable C++ binding with the pinned font files. Geometry tolerance
is 0.01 units. Raster checks permit two device pixels of antialiasing and grid
quantization; they check containment and repeated rendering.

For corpus coverage the bindings also consume the existing pinned
`../Corpus` manifests. These cases check bounded deterministic geometry and the
three specified invalid-markup outcomes, with the existing Apple corpus tests
also checking raster containment. The corpus is robustness coverage; with platform
font fallback the exact geometry may differ.

`shared-adversarial.tsv` tests the host parser, reading and layout APIs with
hostile MathML and LaTeX. Each tab-separated row has a case ID, input format
(`xml` or `latex`), expected outcome, prefix, repeated fragment, suffix,
and repeat count. Concatenating the prefix, the repeated fragment and the suffix
produces the exact input. This keeps multi-megabyte budget cases compact.

A `layout` case must lay out, an `invalid` case must report invalid markup, and
a `limit` case must report the public resource-limit error. `bounded` cases
allow layout or a typed refusal so that platform parser differences do not
obscure robustness regressions. Successful layouts must have finite, bounded
geometry and draw into a fixed 64 × 64 pixel context on platforms with raster
support. Successful parses are also read twice. The fixture includes 48 fixed
character mutations of six XML and LaTeX seeds, generated with a pseudorandom
seed of `0x4d415448`. The cases are checked in so that every binding encounters
identical inputs without relying on language-specific random number generators.

`src/core/tests/shared_fixtures.rs` runs both files in the core's own tests. The core draws no
pixels, so that test checks the ink of the drawing commands instead. Every line must be a case: the
files have no comments or blank lines. The number of cases is in that test and in the test of each
binding (Swift, Kotlin, C# and C++), so change all five when adding or removing one.
