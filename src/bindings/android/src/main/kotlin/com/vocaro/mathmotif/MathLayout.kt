package com.vocaro.mathmotif

import android.graphics.Canvas
import android.graphics.RectF
import java.lang.ref.Reference
import java.util.Collections

/**
 * A laid-out formula. Immutable and thread-safe: lay out off the main thread, draw anywhere.
 *
 * It is one row unless the markup forces a line break or a host width or `math maxwidth` requires
 * one. Its box covers everything it draws, and each row's box everything that row draws, as laid out.
 * A canvas moves each glyph onto its pixel grid, so a host that clips to a box leaves the margin around
 * it that doc/user-guide.md#contracts gives.
 *
 * Lengths are in the units of the style's font size, and y grows downward, as on a canvas.
 * doc/user-guide.md#contracts compares this with the other bindings, and has lifetimes and errors.
 *
 * Lays out `root`, usually a `math` element (whose `display="block"` also selects display style).
 * Throws [MathLayoutException.Unsupported] for elements outside presentation MathML's common subset.
 *
 * Rows are no wider than `maximumWidth`, and the first no wider than `firstRowMaximumWidth`: the
 * space left on the text line where an inline formula starts. Lines break where the markup forces
 * them (`linebreak="newline"`, whatever the width) and otherwise at operators, at relations sooner
 * than sums and at sums sooner than products (MathML 3, 3.1.7). Only a unit that cannot break makes
 * a row wider: see [widestUnbreakableWidth]. A top-level `math`'s valid `maxwidth` can further narrow
 * either host width, never enlarge it. Percentages and unitless multiples use the finite host
 * `maximumWidth` as reference; absolute and font-relative lengths also work with an unbounded host.
 */
public class MathLayout @JvmOverloads @Throws(MathLayoutException::class) constructor(
    root: MathMLNode,
    style: MathStyle,
    maximumWidth: Float = Float.POSITIVE_INFINITY,
    firstRowMaximumWidth: Float? = null,
) {
    /** The width of the formula. */
    public val width: Float

    /** Its height above the first row's baseline. */
    public val ascent: Float

    /** Its height below the first row's baseline, down through the last row. */
    public val descent: Float

    /**
     * The lines of the formula, top to bottom. One, unless the markup forces a break or a host width
     * or `math maxwidth` requires one.
     */
    public val rows: List<Row>

    /** How far the math axis is above the baseline, at the style's font size (the MATH table's AxisHeight). */
    public val axisHeight: Float

    /**
     * The width of the widest unit that cannot break: the narrowest `maximumWidth` at which no row
     * overflows. When it is more than the `maximumWidth` given, a row is wider than that, and a host
     * scales the formula. Tables, fractions, radicals and enclosures count as they were laid out:
     * wrapped as far as the width given asked, and where a row overflows all the same, as far as they
     * go, so that a formula laid out again at this width fits it. A smaller authored `maxwidth` must
     * also be removed or enlarged for that retry; this report does not override it.
     */
    public val widestUnbreakableWidth: Float

    /**
     * One line of a formula. A row retains its drawing resources independently of its parent layout.
     *
     * @property originX The left end of this row's baseline, from the layout's baseline origin.
     * @property originY The same, downward: positive for a row below the first.
     * @property width The row's own box: `width` wide, `ascent` above and `descent` below its baseline.
     * @property elements Where the row draws the marked elements, those with an `id` or an `href`, in
     * document order: what a host needs to follow a click on a link (MathML 3, 6.4.4), or to put an
     * assistive technology's cursor round a part of the formula. An element has a place on each line
     * it is on: on each row it breaks over, and on each line of a part that wraps, as a numerator or a
     * table cell may. An operator that is repeated where a line breaks (`linebreakstyle="duplicate"`)
     * has both of its places. An element that the row does not draw has none: one on another row, in
     * an `mphantom`, not the selected child of its `maction`, or a space without a background.
     *
     * With [MathStyle.links], every element has its places, with an `id` or without, and one that has a box
     * and draws nothing, such as an `mspace` or an `mphantom`, has that box.
     * @property links What each thing that the row draws is drawn for, in the order in which it is drawn:
     * empty unless [MathStyle.links] asks for it.
     */
    public class Row internal constructor(
        public val originX: Float,
        public val originY: Float,
        public val width: Float,
        public val ascent: Float,
        public val descent: Float,
        private val items: List<Drawing.Item>,
        public val elements: List<Element>,
        public val links: List<Link>,
    ) {
        /**
         * Draws this row alone: what a host does to put an inline formula's rows on consecutive text
         * lines. The row's baseline starts at (`x`, `y`).
         */
        public fun draw(canvas: Canvas, x: Float, y: Float) {
            val saved = canvas.save()
            try {
                canvas.translate(x, y)
                for (item in items) item.draw(canvas)
            } finally {
                canvas.restoreToCount(saved)
            }
        }
    }

    /**
     * Where a row draws an element with an `id` or an `href`, or with [MathStyle.links] any element.
     *
     * @property id The element's `id`; `null` when it has none, or an empty one.
     * @property href The element's `href`, as the markup has it (`xlink:href` is read as `href`);
     * `null` when it has none, or an empty one.
     * @property index The element's place in document order, where the root is 0 and every element of the
     * tree counts; `null` without [MathStyle.links]. [MathSource.elementRange] has its markup.
     */
    public class Element internal constructor(
        public val id: String?,
        public val href: String?,
        private val box: RectF,
        public val index: Int?,
    ) {
        /**
         * The element's box from the left end of its row's baseline, y downward, as a row is from the
         * layout's: the box it was laid out in, made larger to cover what it draws. A copy, which the
         * host may change.
         */
        public val frame: RectF get() = RectF(box)
    }

    /**
     * What a glyph, a rule or another thing that a row draws is drawn for.
     *
     * @property element The element that draws it, by its place in document order, as [Element.index] is:
     * the `mfrac` for a fraction bar, the `msqrt` for a radical sign.
     * @property text The part of the element's [MathMLNode.text] that it draws, in UTF-16 units. `null` for
     * what draws no text, such as a rule, a radical sign and the quotation marks of an `ms`, and with
     * [MathLinks.ELEMENTS].
     */
    public class Link internal constructor(
        public val element: Int,
        public val text: MathTextRange?,
        private val box: RectF,
    ) {
        /**
         * Its box from the left end of its row's baseline, y downward: for a glyph, its ink. A copy, which
         * the host may change.
         */
        public val frame: RectF get() = RectF(box)
    }

    /**
     * An element at a point of a layout, or near it: see [elementsAt].
     *
     * @property row Which of the layout's [rows] has the box that was found.
     * @property element The element, with that box: its [Element.frame] is from the left end of that row's
     * baseline.
     * @property distance How far the point is from the box: 0 in it and on its edges.
     */
    public class FoundElement internal constructor(
        public val row: Int,
        public val element: Element,
        public val distance: Float,
    )

    /** The core's `MMLElementBoxes`, zero without elements. */
    private val boxes: Long

    public companion object {
        /**
         * Lets go of the fonts that the package keeps for the next layout: the 16 math fonts that were used last,
         * and the fonts they fell back to. A layout keeps its own for as long as it lasts. The next layout reads its
         * font again, so call this to free the memory. The garbage collector then finds what no layout uses. Any
         * thread may call this, also while others lay out.
         */
        @JvmStatic
        public fun emptyFontCache(): Unit = Fonts.emptyCache()
    }

    init {
        // A font that the core cannot read is as one that is not there.
        val fonts = style.font?.let(Fonts::with) ?: Fonts.with(null) ?: throw MathLayoutException.FontUnavailable()
        val images = LinkedHashMap<String, MathImage>()
        val made = longArrayOf(0)
        val bytes = Tree.handed(root, style.links != MathLinks.OFF) { tree ->
            Native.limit(Native.treeExceeded(tree))?.let { throw MathLayoutException.LimitExceeded(it) }
            style.imageProvider?.let { provider ->
                for (source in Native.treeSources(tree).orEmpty()) provider.image(source)?.let { images[source] = it }
            }
            // Five numbers for each image, as the JNI layer's `layout` says.
            val numbers = DoubleArray(5 * images.size)
            images.values.forEachIndexed { index, image ->
                numbers[5 * index] = image.logicalSize.width.toDouble()
                numbers[5 * index + 1] = image.logicalSize.height.toDouble()
                numbers[5 * index + 2] = when (image.stretchDirection) {
                    MathImageStretchDirection.HORIZONTAL -> 1.0
                    MathImageStretchDirection.VERTICAL -> 2.0
                    null -> 0.0
                }
                numbers[5 * index + 3] = image.italicCorrection?.toDouble() ?: Double.NaN
                numbers[5 * index + 4] = image.topAccentAttachment?.toDouble() ?: Double.NaN
            }
            Native.layout(
                tree, fonts.pointer, style.fontSize.toDouble(), style.color, style.isDisplay, true, style.mathDeviceScale?.toDouble() ?: 0.0,
                images.keys.toTypedArray(), numbers, maximumWidth.toDouble(), firstRowMaximumWidth?.toDouble() ?: Double.NaN,
                // The numbers of `MMLLinks`.
                style.links.ordinal,
                style.locale?.toLanguageTag(),
                made,
            )
        }
        val pointer = made[0]
        boxes = pointer
        if (pointer != 0L) Owned.by(this) { Native.elementBoxesFree(pointer) }
        val layout = LayoutBytes.read(bytes)
        width = layout.width.toFloat()
        ascent = layout.ascent.toFloat()
        descent = layout.descent.toFloat()
        axisHeight = layout.axisHeight.toFloat()
        widestUnbreakableWidth = layout.widestUnbreakableWidth.toFloat()
        rows = Collections.unmodifiableList(Drawing(layout, fonts, images).rows())
        // The core's fonts are in use until here.
        Reference.reachabilityFence(fonts)
    }

    /**
     * The elements whose boxes are no farther than `distance` from the point (`x`, `y`), in a drawing whose
     * first row's baseline starts at (`originX`, `originY`), y downward: the `x` and the `y` that [draw]
     * takes. A finger needs a `distance`, as a script is smaller than it.
     *
     * The closest is first. Of those that are as close, the one that comes later in the document is first,
     * so that an element is before those that hold it. For the link to follow, take the first with an
     * `href`. An element with several boxes, as one that breaks over rows has, is there once, with its
     * closest.
     *
     * These are the elements of [rows]: those with an `id` or an `href`, or with [MathStyle.links] every
     * one. Nothing is found for a point that is not finite, and for a `distance` that is negative or not a
     * number. An infinite `distance` finds them all. See doc/user-guide.md#elements-at-a-point.
     */
    @JvmOverloads
    public fun elementsAt(x: Float, y: Float, distance: Float = 0f, originX: Float = 0f, originY: Float = 0f): List<FoundElement> {
        if (boxes == 0L) return emptyList()
        val found = try {
            // The core's y is upward.
            Native.elementsAt(boxes, x.toDouble() - originX, originY.toDouble() - y, distance.toDouble(), rows.sumOf { it.elements.size })
        } finally {
            Reference.reachabilityFence(this)
        } ?: return emptyList()
        return List(found.size / 3) {
            val row = found[3 * it].toInt()
            FoundElement(row, rows[row].elements[found[3 * it + 1].toInt()], found[3 * it + 2].toFloat())
        }
    }

    /** An insertion line from the first baseline, y down. Offset counts UTF-16 units. */
    public class Caret internal constructor(
        public val element: Int,
        public val offset: Int,
        public val row: Int,
        public val line: RectF,
    )

    /** Insertion lines in reading order with character links. */
    public val carets: List<Caret>
        get() {
            val data = try {
                Native.carets(boxes)
            } finally {
                Reference.reachabilityFence(this)
            }
            return List(data.size / 6) {
                val i = it * 6
                Caret(data[i].toInt(), data[i + 1].toInt(), data[i + 2].toInt(),
                    RectF(data[i + 3].toFloat(), data[i + 4].toFloat(), data[i + 3].toFloat(), data[i + 5].toFloat()))
            }
        }

    /** Nearest index, preferring the left or right side at ties. */
    @JvmOverloads
    public fun nearestCaret(x: Float, y: Float, preferRight: Boolean = false, originX: Float = 0f, originY: Float = 0f): Int? =
        try {
            Native.nearestCaret(boxes, x.toDouble() - originX, originY.toDouble() - y, preferRight).takeIf { it >= 0 }
        } finally {
            Reference.reachabilityFence(this)
        }

    /** Highlights between two caret indices, from the first baseline. */
    public fun selectionRects(anchor: Int, focus: Int): List<RectF> {
        if (anchor < 0 || focus < 0) return emptyList()
        val data = try {
            Native.selectionRects(boxes, anchor, focus)
        } finally {
            Reference.reachabilityFence(this)
        }
        return List(data.size / 4) {
            val i = it * 4
            RectF(data[i].toFloat(), data[i + 1].toFloat(), data[i + 2].toFloat(), data[i + 3].toFloat())
        }
    }

    /**
     * Draws every row at its origin from (`x`, `y`), the left end of the first row's baseline unless
     * that row is indented.
     */
    public fun draw(canvas: Canvas, x: Float, y: Float) {
        for (row in rows) row.draw(canvas, x + row.originX, y + row.originY)
    }
}
