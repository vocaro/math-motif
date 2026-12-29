# Supported presentation elements and attributes

This lists the elements and attributes of [MathML 3, chapter 3](https://www.w3.org/TR/MathML3/chapter3.html), and what Math Motif draws of each. It is written from the table that tests them, `tests/fixtures/formulas/mathml3-attributes.json` ([developer guide](developer-guide.md#attribute-pairs)). The [user guide](user-guide.md#supported-markup) describes how they are drawn.

## `math`

As the specification expects: `scriptsizemultiplier`, `scriptminsize`, `infixlinebreakstyle`, `decimalpoint`, `dir`, `displaystyle`, `display`, `mode`, `mathcolor`, `mathbackground`, `style`.

## `mi`

As the specification expects: the element, `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`, `fontsize`, `color`, `background`, `fontstyle`, `fontfamily`, `style`.

## `mn`

As the specification expects: the element, `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `background`, `fontweight`, `fontstyle`, `fontfamily`, `style`.

Not drawn as the specification expects:

- `dir`: rtl sets the direction that orders neutral characters.

## `mo`

As the specification expects: the element, `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`, `form`, `lspace`, `rspace`, `stretchy`, `symmetric`, `maxsize`, `minsize`, `largeop`, `movablelimits`, `accent`, `linebreak`, `linebreakstyle`, `lineleading`, `linebreakmultchar`, `indentalign`, `indentshift`, `indenttarget`, `indentalignfirst`, `indentshiftfirst`, `indentalignlast`, `indentshiftlast`, `fontfamily`, `style`.

## `mtext`

As the specification expects: `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`, `fontfamily`, `style`.

Not drawn as the specification expects:

- the element: Space around and within a token's content is collapsed.

## `mspace`

As the specification expects: the element, `width`, `height`, `depth`, `mathbackground`, `background`, `linebreak`, `indentalign`, `indentshift`, `indentalignfirst`, `indentshiftfirst`, `indentalignlast`, `indentshiftlast`, `mathcolor`, `style`.

## `ms`

As the specification expects: the element, `lquote`, `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`, `fontfamily`, `style`.

## `mglyph`

As the specification expects: `src`, `width`, `height`, `valign`, `alt`, `index`, `mathbackground`, `mathcolor`, `fontfamily`.

## `mrow`

As the specification expects: the element, `dir`, `mathcolor`, `mathbackground`, `style`.

## `mfrac`

As the specification expects: the element, `linethickness`, `numalign`, `denomalign`, `bevelled`, `mathcolor`, `mathbackground`.

## `msqrt`

As the specification expects: the element, `mathcolor`, `mathbackground`, `style`.

## `mroot`

As the specification expects: the element, `mathcolor`, `mathbackground`.

## `mstyle`

As the specification expects: `indentalign`, `indentshift`, the element, `scriptlevel`, `displaystyle`, `scriptsizemultiplier`, `scriptminsize`, `infixlinebreakstyle`, `decimalpoint`, `veryverythinmathspace`, `verythinmathspace`, `thinmathspace`, `mediummathspace`, `thickmathspace`, `verythickmathspace`, `veryverythickmathspace`, `mathbackground`, `mathcolor`, `dir`, `fontfamily`, `style`.

## `merror`

As the specification expects: the element, `mathcolor`, `mathbackground`.

## `mpadded`

As the specification expects: the element, `height`, `depth`, `width`, `lspace`, `voffset`, `mathbackground`, `mathcolor`.

## `mphantom`

As the specification expects: the element, `mathbackground`, `mathcolor`.

## `mfenced`

As the specification expects: the element, `open`, `close`, `separators`, `mathcolor`, `mathbackground`.

## `menclose`

As the specification expects: `notation`, `mathcolor`, `mathbackground`.

## `msub`

As the specification expects: the element, `subscriptshift`, `mathcolor`, `mathbackground`.

## `msup`

As the specification expects: the element, `superscriptshift`, `mathcolor`, `mathbackground`.

## `msubsup`

As the specification expects: the element, `subscriptshift`, `superscriptshift`, `mathcolor`, `mathbackground`.

## `munder`

As the specification expects: the element, `accentunder`, `align`, `mathcolor`, `mathbackground`.

## `mover`

As the specification expects: the element, `accent`, `align`, `mathcolor`, `mathbackground`.

## `munderover`

As the specification expects: the element, `accent`, `accentunder`, `align`, `mathcolor`, `mathbackground`.

## `mmultiscripts`

As the specification expects: `subscriptshift`, `superscriptshift`, the element, `mathcolor`, `mathbackground`.

## `mprescripts`

As the specification expects: the element.

## `none`

As the specification expects: the element.

## `mtable`

As the specification expects: the element, `align`, `rowalign`, `columnalign`, `groupalign`, `alignmentscope`, `columnwidth`, `width`, `rowspacing`, `columnspacing`, `rowlines`, `columnlines`, `frame`, `framespacing`, `equalrows`, `equalcolumns`, `displaystyle`, `side`, `minlabelspacing`, `mathcolor`, `mathbackground`.

## `mlabeledtr`

As the specification expects: the element, `rowalign`, `columnalign`, `groupalign`, `mathcolor`, `mathbackground`.

## `mtr`

As the specification expects: the element, `rowalign`, `columnalign`, `groupalign`, `mathbackground`, `mathcolor`.

## `mtd`

As the specification expects: the element, `rowspan`, `columnspan`, `rowalign`, `columnalign`, `groupalign`, `mathbackground`, `mathcolor`.

## `maligngroup`

As the specification expects: the element, `groupalign`, `mathcolor`, `mathbackground`.

## `malignmark`

As the specification expects: the element, `edge`, `mathcolor`, `mathbackground`.

## `mstack`

As the specification expects: the element, `align`, `stackalign`, `charalign`, `charspacing`, `mathcolor`, `mathbackground`.

## `mlongdiv`

As the specification expects: the element, `longdivstyle`, `align`, `stackalign`, `charalign`, `charspacing`, `mathcolor`, `mathbackground`.

## `msgroup`

As the specification expects: the element, `position`, `shift`, `mathcolor`, `mathbackground`.

## `msrow`

As the specification expects: the element, `position`, `mathcolor`, `mathbackground`.

## `mscarries`

As the specification expects: the element, `position`, `location`, `crossout`, `scriptsizemultiplier`, `mathcolor`, `mathbackground`.

## `mscarry`

As the specification expects: the element, `location`, `crossout`, `mathcolor`, `mathbackground`.

## `msline`

As the specification expects: the element, `length`, `position`, `leftoverhang`, `rightoverhang`, `mslinethickness`, `mathcolor`, `mathbackground`.

## `maction`

As the specification expects: the element, `selection`, `actiontype`, `mathcolor`, `mathbackground`.

## `semantics`

As the specification expects: the element, `mathcolor`, `mathbackground`.

## Not in the table

| Element | Attribute | Reason |
| --- | --- | --- |
| mo | fence | Says what the operator is, with no prescribed drawing (3.2.5.2). |
| mo | separator | Says what the operator is, with no prescribed drawing (3.2.5.2). |
| mi, mn, mo, mtext, ms | mathvariant: initial, tailed, looped, stretched | Needs a font with the [Arabic mathematical letters](user-guide.md#arabic-mathematical-letters), which the font of these formulas lacks; `arabic_variants.rs` covers them with a font of its own. |
| mi, mn, mo, mtext, ms, mstyle | fontfamily: a font's name | Drawn, but what it draws depends on the fonts of the host; `css_styles.rs` covers it with a font of its own. |
| math | maxwidth, overflow | Defined in chapter 2. |
| math | altimg, altimg-width, altimg-height, altimg-valign, alttext, cdgroup | Defined in chapter 2; for renderers that do not draw MathML. |
| any | id, class, href, xref | Defined in chapter 2; `id` is tested as what `indenttarget` names. |
| annotation, annotation-xml | encoding, cd, name, src | Defined in chapter 5; `annotation-xml`'s encoding is tested under `semantics`. |
