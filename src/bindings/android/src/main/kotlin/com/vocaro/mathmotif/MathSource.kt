package com.vocaro.mathmotif

import java.lang.ref.Reference

/** A part of a text, from [start] up to [end], in UTF-16 units: what `text.substring(start, end)` gives. */
public data class MathTextRange(val start: Int, val end: Int)

/**
 * A formula parsed from its markup, with where in the markup each element and each character of its text is.
 * [MathLayout] lays out [node]. With [MathStyle.links], the layout names an element by its place in document
 * order, and a source has the markup of that element.
 *
 * Places are in UTF-16 units from the start of the markup, as a [String] has them. A document that is parsed
 * from bytes has them in its decoded text, without a byte order mark. Any thread may use a source. The core's
 * memory is freed soon after the garbage collector finds that nothing refers to it.
 *
 * @property node The formula.
 */
public class MathSource private constructor(public val node: MathMLNode, private val pointer: Long) {
    init {
        val source = pointer
        Owned.by(this) { Native.sourceFree(source) }
    }

    /**
     * The markup of the element at [index] in document order, where the root is 0: in MathML from its start
     * tag through its end tag, and in LaTeX what the element was made from. For an element that the parser
     * adds and nothing is written for, it is empty and at the place where the element belongs. `null` when
     * there is no such element.
     */
    public fun elementRange(index: Int): MathTextRange? = try {
        if (index < 0) null else range(Native.sourceElement(pointer, index))
    } finally {
        Reference.reachabilityFence(this)
    }

    /**
     * The markup of a part of the text of the element at [index], such as [MathLayout.Link.text]. A character
     * that an entity, a character reference or a LaTeX command stands for has all of it. `null` for an
     * element without text, and when there is no such element.
     */
    public fun textRange(index: Int, text: MathTextRange): MathTextRange? = try {
        if (index < 0 || text.start < 0 || text.end < text.start) null else range(Native.sourceText(pointer, index, text.start, text.end))
    } finally {
        Reference.reachabilityFence(this)
    }

    private fun range(places: LongArray?): MathTextRange? = places?.let { MathTextRange(it[0].toInt(), it[1].toInt()) }

    public companion object {
        /** Parses a MathML document or fragment, as [MathMLNode.parse] does. */
        @JvmStatic
        @Throws(MathSourceException::class)
        public fun parse(xml: ByteArray): MathSource = parse(xml, false)

        /** Parses LaTeX math, as [MathMLNode.parseLatex] does. */
        @JvmStatic
        @Throws(MathSourceException::class)
        public fun parseLatex(latex: String): MathSource = parse(latex.toByteArray(Charsets.UTF_8), true)

        private fun parse(markup: ByteArray, isLatex: Boolean): MathSource {
            val places = longArrayOf(0, -1)
            val bytes = try {
                Native.parseWithSource(markup, isLatex, places)
            } catch (error: MathLayoutException) {
                throw MathSourceException(error, places[1].takeIf { it >= 0 }?.toInt())
            }
            val node = try {
                Tree.decode(bytes)
            } catch (failure: Throwable) {
                Native.sourceFree(places[0])
                throw failure
            }
            return MathSource(node, places[0])
        }
    }
}

/**
 * Why markup was not parsed, and where: what [MathSource] throws.
 *
 * @property error Why, as [MathMLNode.parse] throws it.
 * @property offset The place in the markup of what is at fault, in UTF-16 units as [MathSource] has them;
 * `null` where the parser knows none, as for an encoding that it cannot read.
 */
public class MathSourceException internal constructor(
    public val error: MathLayoutException,
    public val offset: Int?,
) : Exception(error.message, error)
