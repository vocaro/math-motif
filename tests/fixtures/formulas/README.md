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
`../corpora` manifests. These cases check bounded deterministic geometry and the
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

`shared-trees.tsv` has trees that each binding builds from its own nodes, with no markup: one at
each bound on a formula and on a tree that an app builds, and one past it. Each tab-separated row
has a case ID, the expected outcome, the English reading (`-` means not checked, and an empty field
means that nothing is read), the number of `mrow` elements nested between the `math` root and the
parent, the parent's name, how often the parent lists the leaf, the leaf's name, a fragment of the
leaf's text and its repeat count, and the name of the leaf's attribute (`-` means none), a fragment
of its value and its repeat count. The parent lists one leaf node again and again, as an app's tree
may list one node under many parents, where the binding has nodes that can be shared.

A `layout` case must lay out and a `limit` case must report the public resource-limit error. The
reading is checked for both: a tree past a bound is read without what is past it. The `text` cases
set a small `mathsize`, which keeps their width inside its own bound. The `handed` cases are at
the bounds on what is handed to the core: an `maction` draws one child and is handed all of them,
and an attribute counts by its bytes of UTF-8.

`shared-encodings.tsv` has documents with an XML declaration that names an encoding, or fails
to. The core reads the declaration for every binding, and the platform only decodes, so each case
has one answer everywhere. Each tab-separated row has a case ID, the expected outcome, the document
and the text of the root's first child (`-` where there is none). In the document, `%` and two
hexadecimal digits stand for one byte, and every other character for its bytes of UTF-8. A `text`
case must parse, and an `encoding` case must report invalid markup with the reason `encoding`. The
`text` cases name only ISO-8859-1 and windows-1252, which every platform's decoder and the core's
tables have. The C++ and C# packages have no decoder outside Windows: with a library that has no
tables there, a `text` case is an `encoding` case. `src/core/tests/parser.rs` and
`src/capi/tests/version.rs` run the cases in the core and through the C interface, with a host's
decoder of their own. The number of cases is in those two, in
`src/bindings/windows/native/tests/windows.rs` and in the test of each binding.

`shared-parser.tsv` has documents and what the parser makes of them. Each tab-separated row has a case
ID, the expected outcome, the document and the result. In the document and in the result, `%` and two
hexadecimal digits stand for one byte, as in `shared-encodings.tsv`. A `tree` case must parse to the
tree of the result, an `invalid` case must report invalid markup with the result as its reason, and a
`limit` case must report the public resource-limit error (the result is `-`).

A tree is written on one line. An element is its name, then its attributes in brackets in the order of
their names, its text in quotation marks, `@` and the text before it in its token for a `malignmark`,
and its children in parentheses. Attributes, text and children that it does not have are left out:
`math(mi[id="i"]"x" mrow)`. Each binding places a mark in its own units, so the case has the text and
not a number. The tests of the core and of each binding run the cases, and each has their number.

`shared-errors.tsv` has a case of each class of error, so that a host can tell bad markup from what
is not the markup's fault. Each tab-separated row has a case ID, the source, the input, the number of
the C interface's `MMLStatus`, the class of the error and its text (`-` means none). In the input,
`⟦3*ab⟧` stands for `ababab`: each test writes it out before it uses the input. A `mathml` or
`latex` source is parsed, and a `layout` source is MathML that is parsed and laid out; either must fail
with the error of the class and with the text. A `status` source is a status that the core answers
only for a defect, for a missing font or from a build without a parser, none of which a test can
bring about through a binding's public API. For such a case the input is the detail that comes with
the status, and the test hands both to the function that makes the binding's error of a status. The
classes are `unsupported`, `limit` and `invalid` for the markup, and `font`, `internal` and `parser`
for a font that cannot be used, a defect in the library and a build without the parser, whose name is
the text. The text of a `limit` is the name of the bound, and each bound has a case. `src/capi/tests/errors.rs` runs the cases through the C interface and holds each number to
its status. The number of cases is there and in the test of each binding.

`shared-named-faces.tsv` has which face of a font family an `mglyph`'s `fontfamily` draws with. Each
tab-separated row has a case ID, the faces of the family, the face that is named (its number, from 0, or
`family` for the family's name), the styles asked for and the number of the face that draws. A face is its
weight, its width in percent and its slope. `src/core/tests/named_faces.rs` and the tests of the Swift and
Kotlin packages run the cases, and each has their number. The Windows library uses the core's choice.

`shared-elements-at-point.tsv` has which elements a layout finds at a point, with Ahem at 20 units. Each
tab-separated row has a case ID, `off` or `elements` for the style's links, MathML, an anchor, a place, a
distance and what is found. The anchor is a row and an element of it, as `0:over`, and the place is a part
of that element's width from its left edge and of its height from its top, so that `0.5,0.5` is its middle
and `0.5,1.1` below it. Without an anchor (`-`), the place is from the baseline origin, y downward. What is
found is in order: the row, the element and its distance, or `-` for nothing. An element is named by its
`id`, or as `#0` by its index. `src/core/tests/elements_at_point.rs`, `src/capi/tests/links.rs` and the
tests of the four bindings run the cases, and each has their number.

`shared-languages.tsv` has the words that Content MathML supplies for cases and operators. Each tab-separated
row has a case ID, the language of the style (`-` means none), the markup and Presentation MathML that is
drawn the same, which has the words in it. The two layouts must have the same width, ascent and descent, the
second in a style without a language. In Ahem, in which each character is as wide as the text is high, the
words of different lengths make different widths. The tests of the core and of each binding run the cases, and
each has their number.

`src/core/tests/shared_fixtures.rs` runs `shared-layout.tsv` and `shared-adversarial.tsv` in the
core's own tests. The core draws no pixels, so that test checks the ink of the drawing commands
instead. `src/capi/tests/tree.rs` runs `shared-trees.tsv` through the C interface, where a host's
tree is handed over. Every line must be a case: the files have no comments or blank lines. The
number of cases is in the Rust test and in the test of each binding (Swift, Kotlin, C# and C++), so
change all five when adding or removing one.
