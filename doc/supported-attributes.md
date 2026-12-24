# Supported presentation elements and attributes

This lists the elements and attributes of [MathML 3, chapter 3](https://www.w3.org/TR/MathML3/chapter3.html), and what Math Motif draws of each. It is written from the table that tests them, `tests/fixtures/core/mathml3-attributes.json` ([developer guide](developer-guide.md#attribute-pairs)). The [user guide](user-guide.md#supported-markup) describes how they are drawn.

## `math`

As the specification expects: `scriptsizemultiplier`, `scriptminsize`, `infixlinebreakstyle`, `decimalpoint`, `dir`, `displaystyle`, `display`, `mathcolor`, `mathbackground`.

## `mi`

As the specification expects: the element, `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`, `fontsize`, `color`, `fontstyle`.

Not drawn as the specification expects:

- `background`: A deprecated spelling of mathbackground.

## `mn`

As the specification expects: the element, `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `fontweight`, `fontstyle`.

Not drawn as the specification expects:

- `dir`: rtl sets the direction that orders neutral characters.

## `mo`

As the specification expects: the element, `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`, `form`, `lspace`, `rspace`, `stretchy`, `symmetric`, `maxsize`, `minsize`, `largeop`, `movablelimits`, `accent`, `linebreak`, `linebreakstyle`, `lineleading`, `linebreakmultchar`, `indentalign`, `indentshift`, `indenttarget`, `indentalignfirst`, `indentshiftfirst`, `indentalignlast`, `indentshiftlast`.

## `mtext`

As the specification expects: `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`.

Not drawn as the specification expects:

- the element: Space around and within a token's content is collapsed.

## `mspace`

As the specification expects: the element, `width`, `height`, `depth`, `mathbackground`, `linebreak`, `indentalign`, `indentshift`, `indentalignfirst`, `indentshiftfirst`, `indentalignlast`, `indentshiftlast`, `mathcolor`.

## `ms`

As the specification expects: `mathvariant`, `mathsize`, `mathcolor`, `mathbackground`, `dir`.

Not drawn as the specification expects:

- the element: A quote character in the content is visibly escaped.

## `mglyph`

As the specification expects: `src`, `width`, `height`, `valign`, `alt`, `index`, `fontfamily`, `mathbackground`, `mathcolor`.

## `mrow`

As the specification expects: the element, `dir`, `mathcolor`, `mathbackground`.

## `mfrac`

As the specification expects: the element, `linethickness`, `numalign`, `denomalign`, `bevelled`, `mathcolor`, `mathbackground`.

## `msqrt`

As the specification expects: the element, `mathcolor`, `mathbackground`.

## `mroot`

As the specification expects: the element, `mathcolor`, `mathbackground`.

## `mstyle`

As the specification expects: `indentalign`, `indentshift`, the element, `scriptlevel`, `displaystyle`, `scriptsizemultiplier`, `scriptminsize`, `infixlinebreakstyle`, `decimalpoint`, `veryverythinmathspace`, `verythinmathspace`, `thinmathspace`, `mediummathspace`, `thickmathspace`, `verythickmathspace`, `veryverythickmathspace`, `mathbackground`, `mathcolor`, `dir`.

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

As the specification expects: the element, `rowalign`, `columnalign`, `groupalign`, `mathcolor`.

Not drawn as the specification expects:

- `mathbackground`: The element's box is filled with the color.

## `mtr`

As the specification expects: the element, `rowalign`, `columnalign`, `groupalign`, `mathcolor`.

Not drawn as the specification expects:

- `mathbackground`: The row's box is filled with the color.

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

As the specification expects: the element, `selection`, `mathcolor`, `mathbackground`.

Not drawn as the specification expects:

- `actiontype`: statusline draws the first child, whatever selection says.
- `actiontype`: tooltip draws the first child, whatever selection says.

## `semantics`

As the specification expects: `mathcolor`, `mathbackground`.

Not drawn as the specification expects:

- the element: Where the first child is content markup, the presentation annotation is drawn.

## Not in the table

| Element | Attribute | Reason |
| --- | --- | --- |
| mo | fence | Says what the operator is, with no prescribed drawing (3.2.5.2). |
| mo | separator | Says what the operator is, with no prescribed drawing (3.2.5.2). |
| mi, mn, mo, mtext, ms | mathvariant: initial, tailed, looped, stretched | No test font has the Arabic mathematical forms; `arabic_variants.rs` covers them with a font of its own. |
| mi, mn, mo, mtext, ms | fontfamily | Deprecated; what it draws depends on the fonts of the host. |
| math | maxwidth, overflow | Defined in chapter 2. |
| math | altimg, altimg-width, altimg-height, altimg-valign, alttext, cdgroup | Defined in chapter 2; for renderers that do not draw MathML. |
| any | id, class, style, href, xref | Defined in chapter 2; `id` is tested as what `indenttarget` names. |
| annotation, annotation-xml | encoding, cd, name, src | Defined in chapter 5; `annotation-xml`'s encoding is tested under `semantics`. |
