# Shared layout regressions

`shared-layout.tsv` holds named cases drawn from the Apple table, line-breaking,
RTL, script, legacy glyph, image, variation and enclosure suites. The same cases run through the
public layouts on Apple, Android and Windows. Fields are the case ID, font file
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
