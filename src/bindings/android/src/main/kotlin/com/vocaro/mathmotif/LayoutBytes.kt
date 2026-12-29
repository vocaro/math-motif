package com.vocaro.mathmotif

import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * A layout as it crosses from the core in one array of bytes, read into what the array has: the
 * core's own lengths and coordinates, with y upward. `src/capi/src/bytes.rs` writes the array and says
 * what its bytes are. Nothing here is Android's, so the host tests in `src/test` read an array without
 * a device.
 */
internal class LayoutBytes(
    val width: Double,
    val ascent: Double,
    val descent: Double,
    val axisHeight: Double,
    val widestUnbreakableWidth: Double,
    /** The `MMLFace` pointer of each face, which a run of glyphs names by its place here. */
    val faces: LongArray,
    val rows: List<Row>,
) {
    /** A rectangle from its least corner. */
    class Rect(val x: Double, val y: Double, val width: Double, val height: Double)

    class Row(
        val x: Double, val y: Double, val width: Double, val ascent: Double, val descent: Double,
        val commands: List<Command>, val elements: List<Element>, val links: List<Link>,
    )

    /** An empty text is an attribute that the element does not have, and a negative index none. */
    class Element(val id: String, val href: String, val frame: Rect, val index: Long)

    /**
     * What a command, or its glyphs from `firstGlyph` up to `endGlyph`, is drawn for: the text of `element` from
     * `textStart` up to `textEnd`, both -1 for none.
     */
    class Link(
        val command: Int, val firstGlyph: Int, val endGlyph: Int, val element: Int, val textStart: Int, val textEnd: Int, val frame: Rect,
    )

    /** One thing to draw, at (`x`, `y`) from the left end of its row's baseline, in a color that is not premultiplied. */
    sealed class Command(val x: Double, val y: Double, val red: Double, val green: Double, val blue: Double, val alpha: Double)

    /**
     * @property transform a, b, c, d, tx and ty of what each glyph is changed by about its own origin.
     * @property positions An x and a y for each glyph.
     */
    class Glyphs(
        x: Double, y: Double, red: Double, green: Double, blue: Double, alpha: Double,
        val face: Int, val size: Double, val isReflected: Boolean, val reflectionWidth: Double, val transform: DoubleArray,
        val ink: Rect, val glyphs: IntArray, val positions: DoubleArray,
    ) : Command(x, y, red, green, blue, alpha)

    class Fill(x: Double, y: Double, red: Double, green: Double, blue: Double, alpha: Double, val rect: Rect) :
        Command(x, y, red, green, blue, alpha)

    /**
     * @property verbs One of [MOVE], [LINE], [QUAD], [CURVE] and [CLOSE] for each element.
     * @property points Three points for each element, an x and a y for each.
     */
    class Path(
        x: Double, y: Double, red: Double, green: Double, blue: Double, alpha: Double,
        val isFilled: Boolean, val lineWidth: Double, val dashes: DoubleArray, val verbs: IntArray, val points: DoubleArray,
    ) : Command(x, y, red, green, blue, alpha)

    class Image(x: Double, y: Double, red: Double, green: Double, blue: Double, alpha: Double, val source: String, val rect: Rect) :
        Command(x, y, red, green, blue, alpha)

    companion object {
        /** The version of the format that this reads: `LAYOUT_FORMAT` in `src/capi/src/bytes.rs`. */
        const val FORMAT = 2

        // The numbers of `MMLCommandKind` and of `MMLPathVerb`.
        const val GLYPHS = 0
        const val RECT = 1
        const val PATH = 2
        const val IMAGE = 3
        const val MOVE = 0
        const val LINE = 1
        const val QUAD = 2
        const val CURVE = 3
        const val CLOSE = 4

        /**
         * The layout that `bytes` is. Throws an [IllegalStateException] for an array of another version
         * of the format, and for one that is not what this version has: a library that is not of this
         * package's sources wrote it.
         */
        fun read(bytes: ByteArray): LayoutBytes {
            val input = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
            ByteFormat.expect("layout", FORMAT, input)
            try {
                val layout = Reader(input).layout()
                check(!input.hasRemaining()) { "${input.remaining()} bytes follow the layout" }
                return layout
            } catch (failure: RuntimeException) {
                throw ByteFormat.malformed("layout", failure)
            }
        }
    }

    private class Reader(private val input: ByteBuffer) {
        fun layout(): LayoutBytes {
            val width = input.double
            val ascent = input.double
            val descent = input.double
            val axisHeight = input.double
            val widestUnbreakableWidth = input.double
            val faces = LongArray(count(Long.SIZE_BYTES)) { input.long }
            val rows = List(count(rowBytes)) { row() }
            return LayoutBytes(width, ascent, descent, axisHeight, widestUnbreakableWidth, faces, rows)
        }

        private fun row(): Row {
            val x = input.double
            val y = input.double
            val width = input.double
            val ascent = input.double
            val descent = input.double
            val commands = List(count(commandBytes)) { command() }
            val elements = List(count(elementBytes)) { Element(string(), string(), rect(), input.long) }
            val links = List(count(linkBytes)) { link() }
            return Row(x, y, width, ascent, descent, commands, elements, links)
        }

        private fun link(): Link {
            val command = input.int
            val firstGlyph = input.int
            val endGlyph = input.int
            val element = input.int
            val textStart = input.int
            val textEnd = input.int
            check(command >= 0 && firstGlyph >= 0 && endGlyph >= firstGlyph && element >= 0 && textEnd >= textStart && textStart >= -1) { "a link to nothing" }
            return Link(command, firstGlyph, endGlyph, element, textStart, textEnd, rect())
        }

        private fun command(): Command {
            val kind = input.int
            val x = input.double
            val y = input.double
            val red = input.double
            val green = input.double
            val blue = input.double
            val alpha = input.double
            return when (kind) {
                GLYPHS -> {
                    val face = input.int
                    val size = input.double
                    val isReflected = flag()
                    val reflectionWidth = input.double
                    val transform = DoubleArray(6) { input.double }
                    val ink = rect()
                    val count = count(Int.SIZE_BYTES + 2 * Double.SIZE_BYTES)
                    val glyphs = IntArray(count) { input.int }
                    val positions = DoubleArray(2 * count) { input.double }
                    Glyphs(x, y, red, green, blue, alpha, face, size, isReflected, reflectionWidth, transform, ink, glyphs, positions)
                }
                RECT -> Fill(x, y, red, green, blue, alpha, rect())
                PATH -> {
                    val isFilled = flag()
                    val lineWidth = input.double
                    val dashes = DoubleArray(count(Double.SIZE_BYTES)) { input.double }
                    val count = count(Int.SIZE_BYTES + 6 * Double.SIZE_BYTES)
                    val verbs = IntArray(count)
                    val points = DoubleArray(6 * count)
                    for (index in 0 until count) {
                        verbs[index] = input.int
                        check(verbs[index] in MOVE..CLOSE) { "no path verb has the number ${verbs[index]}" }
                        for (place in 0 until 6) points[6 * index + place] = input.double
                    }
                    Path(x, y, red, green, blue, alpha, isFilled, lineWidth, dashes, verbs, points)
                }
                IMAGE -> Image(x, y, red, green, blue, alpha, string(), rect())
                else -> throw IllegalStateException("no command has the kind $kind")
            }
        }

        /** How many things follow, each of `size` bytes or more: never more than the rest of the array has room for. */
        private fun count(size: Int): Int {
            val count = input.int
            check(count >= 0 && count <= input.remaining() / size) { "a count of $count with ${input.remaining()} bytes left" }
            return count
        }

        private fun flag(): Boolean = when (val value = input.int) {
            0 -> false
            1 -> true
            else -> throw IllegalStateException("$value is neither true nor false")
        }

        private fun rect() = Rect(input.double, input.double, input.double, input.double)

        private fun string(): String = ByteFormat.string(input)

        // The least that each has: a row its five numbers and three counts, a command its kind, origin and
        // color, an element two counts, a rectangle and its place, and a link six numbers and a rectangle.
        private val rowBytes = 5 * Double.SIZE_BYTES + 3 * Int.SIZE_BYTES
        private val commandBytes = Int.SIZE_BYTES + 6 * Double.SIZE_BYTES
        private val elementBytes = 2 * Int.SIZE_BYTES + 4 * Double.SIZE_BYTES + Long.SIZE_BYTES
        private val linkBytes = 6 * Int.SIZE_BYTES + 4 * Double.SIZE_BYTES
    }
}
