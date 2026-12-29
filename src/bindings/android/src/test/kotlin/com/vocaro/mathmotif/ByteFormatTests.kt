package com.vocaro.mathmotif

import java.io.File
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * The arrays of bytes that cross from the core, read on the host from `tests/fixtures/android`: the
 * tree and the layout that `src/capi/tests/bytes.rs` holds the core's writers to, which have every part
 * of their formats, each value another. A change to what the core writes changes those files, and
 * fails here until the readers follow.
 */
class ByteFormatTests {
    private fun fixture(name: String): ByteArray = File(System.getProperty("mathMotifByteFixtures"), name).readBytes()

    private fun refusal(read: () -> Unit): String {
        try {
            read()
        } catch (refusal: IllegalStateException) {
            return refusal.message!!
        }
        throw AssertionError("the bytes were read")
    }

    private fun assertRect(x: Double, y: Double, width: Double, height: Double, rect: LayoutBytes.Rect) =
        assertEquals(listOf(x, y, width, height), listOf(rect.x, rect.y, rect.width, rect.height))

    private fun assertCommand(x: Double, y: Double, color: List<Double>, command: LayoutBytes.Command) =
        assertEquals(listOf(x, y) + color, listOf(command.x, command.y, command.red, command.green, command.blue, command.alpha))

    @Test
    fun aTreeIsReadAsItWasWritten() {
        val math = Tree.decode(fixture("tree.bin"))
        assertEquals("math", math.name)
        assertEquals(mapOf("alttext" to "", "display" to "block"), math.attributes)
        assertEquals(listOf("alttext", "display"), math.attributes.keys.toList())
        assertEquals("", math.text)
        assertNull(math.tokenTextOffset)
        assertEquals(listOf("mrow", "mspace"), math.children.map { it.name })

        val row = math.children[0]
        assertEquals(mapOf("id" to "r"), row.attributes)
        assertEquals(listOf("mi", "mn"), row.children.map { it.name })
        val token = row.children[0]
        assertEquals("a\uFFFC\uD835\uDD38b", token.text)
        assertTrue(token.attributes.isEmpty())
        assertEquals(listOf("mglyph", "malignmark", "malignmark"), token.children.map { it.name })
        assertEquals(mapOf("alt" to "é", "src" to "s.png"), token.children[0].attributes)
        assertEquals(mapOf("edge" to "right"), token.children[1].attributes)
        // After the letter that is two units.
        assertEquals(listOf(null, 4, null), token.children.map { it.tokenTextOffset })
        assertEquals("1", row.children[1].text)
        assertTrue(row.children[1].children.isEmpty())

        val space = math.children[1]
        assertTrue(space.attributes.isEmpty() && space.children.isEmpty() && space.text.isEmpty())
    }

    @Test
    fun aLayoutIsReadAsItWasWritten() {
        val layout = LayoutBytes.read(fixture("layout.bin"))
        assertEquals(
            listOf(101.5, 102.5, 103.5, 104.5, 105.5),
            listOf(layout.width, layout.ascent, layout.descent, layout.axisHeight, layout.widestUnbreakableWidth),
        )
        assertArrayEquals(longArrayOf(0x1122334455667788, -2), layout.faces)
        assertEquals(2, layout.rows.size)

        val first = layout.rows[0]
        assertEquals(listOf(1.0, 2.0, 3.0, 4.0, 5.0), listOf(first.x, first.y, first.width, first.ascent, first.descent))
        assertEquals(3, first.commands.size)

        val run = first.commands[0] as LayoutBytes.Glyphs
        assertCommand(11.0, 12.0, listOf(0.125, 0.25, 0.375, 0.5), run)
        assertEquals(1, run.face)
        assertEquals(21.5, run.size, 0.0)
        assertTrue(run.isReflected)
        assertEquals(22.5, run.reflectionWidth, 0.0)
        assertArrayEquals(doubleArrayOf(23.0, 24.0, 25.0, 26.0, 27.0, 28.0), run.transform, 0.0)
        assertRect(41.0, 42.0, 43.0, 44.0, run.ink)
        assertArrayEquals(intArrayOf(7, 65535), run.glyphs)
        assertArrayEquals(doubleArrayOf(31.0, 32.0, 33.0, 34.0), run.positions, 0.0)

        val fill = first.commands[1] as LayoutBytes.Fill
        assertCommand(13.0, 14.0, listOf(0.0, 0.0, 0.0, 1.0), fill)
        assertRect(51.0, 52.0, 53.0, 54.0, fill.rect)

        val filled = first.commands[2] as LayoutBytes.Path
        assertCommand(15.0, 16.0, listOf(1.0, 0.75, 0.625, 0.875), filled)
        assertTrue(filled.isFilled)
        assertEquals(61.5, filled.lineWidth, 0.0)
        assertEquals(0, filled.dashes.size)
        assertArrayEquals(
            intArrayOf(LayoutBytes.MOVE, LayoutBytes.LINE, LayoutBytes.QUAD, LayoutBytes.CURVE, LayoutBytes.CLOSE), filled.verbs,
        )
        // The points of element n are from 100n + 1 through 100n + 6.
        assertArrayEquals(DoubleArray(30) { 100.0 * (it / 6 + 1) + it % 6 + 1 }, filled.points, 0.0)

        assertEquals(2, first.elements.size)
        assertEquals(listOf("x\uD835\uDD38", "#top"), listOf(first.elements[0].id, first.elements[0].href))
        assertRect(91.0, 92.0, 93.0, 94.0, first.elements[0].frame)
        assertEquals(listOf("", "h"), listOf(first.elements[1].id, first.elements[1].href))
        assertRect(95.0, 96.0, 97.0, 98.0, first.elements[1].frame)
        assertEquals(listOf(7L, -1L), first.elements.map { it.index })

        val links = first.links.map { listOf(it.command, it.firstGlyph, it.endGlyph, it.element, it.textStart, it.textEnd) }
        assertEquals(listOf(listOf(0, 1, 2, 5, 3, 6), listOf(1, 0, 0, 4, -1, -1)), links)
        assertRect(111.0, 112.0, 113.0, 114.0, first.links[0].frame)
        assertRect(115.0, 116.0, 117.0, 118.0, first.links[1].frame)

        val second = layout.rows[1]
        assertEquals(listOf(6.0, -7.0, 8.0, 9.0, 10.0), listOf(second.x, second.y, second.width, second.ascent, second.descent))
        assertEquals(2, second.commands.size)
        assertTrue(second.elements.isEmpty() && second.links.isEmpty())

        val stroked = second.commands[0] as LayoutBytes.Path
        assertCommand(17.0, 18.0, listOf(0.5, 0.5, 0.5, 0.5), stroked)
        assertFalse(stroked.isFilled)
        assertEquals(62.5, stroked.lineWidth, 0.0)
        assertArrayEquals(doubleArrayOf(71.0, 72.0, 73.0), stroked.dashes, 0.0)
        assertArrayEquals(intArrayOf(LayoutBytes.MOVE, LayoutBytes.LINE), stroked.verbs)
        assertArrayEquals(DoubleArray(12) { 100.0 * (it / 6 + 1) + it % 6 + 1 }, stroked.points, 0.0)

        val image = second.commands[1] as LayoutBytes.Image
        assertCommand(19.0, 20.0, listOf(0.25, 0.5, 0.75, 1.0), image)
        assertEquals("img/π.png", image.source)
        assertRect(81.0, 82.0, 83.0, 84.0, image.rect)
    }

    @Test
    fun theFixturesHaveTheVersionsThatAreRead() {
        assertEquals(Tree.FORMAT, fixture("tree.bin")[0].toInt())
        assertEquals(LayoutBytes.FORMAT, fixture("layout.bin")[0].toInt())
    }

    @Test
    fun anotherVersionOfAFormatIsRefusedByBothNumbers() {
        for ((what, known, name, read) in listOf<Format>(
            Format("tree", Tree.FORMAT, "tree.bin") { Tree.decode(it) },
            Format("layout", LayoutBytes.FORMAT, "layout.bin") { LayoutBytes.read(it) },
        )) {
            for (other in listOf(0, known + 1, 255)) {
                val bytes = fixture(name)
                bytes[0] = other.toByte()
                val message = refusal { read(bytes) }
                assertTrue(message, message.contains("writes version $other of the $what's bytes"))
                assertTrue(message, message.contains("reads version $known."))
            }
            val message = refusal { read(ByteArray(0)) }
            assertTrue(message, message.contains("reads version $known."))
        }
    }

    private data class Format(val what: String, val known: Int, val name: String, val read: (ByteArray) -> Unit)

    @Test
    fun bytesThatAreNotOfTheFormatAreRefused() {
        val tree = fixture("tree.bin")
        val layout = fixture("layout.bin")
        // Cut short anywhere, and with more after the end.
        for (length in 1 until tree.size) {
            val message = refusal { Tree.decode(tree.copyOf(length)) }
            assertTrue(message, message.contains("wrote a tree that this package cannot read"))
        }
        for (length in 1 until layout.size) {
            val message = refusal { LayoutBytes.read(layout.copyOf(length)) }
            assertTrue(message, message.contains("wrote a layout that this package cannot read"))
        }
        assertTrue(refusal { Tree.decode(tree + 0.toByte()) }.contains("1 bytes follow the tree"))
        assertTrue(refusal { LayoutBytes.read(layout + 0.toByte()) }.contains("1 bytes follow the layout"))

        // An element that neither opens nor closes.
        val marked = tree.copyOf()
        marked[1] = 3
        assertTrue(refusal { Tree.decode(marked) }.contains("3 neither opens nor closes an element"))
    }

    /** Where the first row's commands start: after the version, five lengths, two faces and the row's own five lengths, with their counts. */
    private val firstCommand = 1 + 5 * 8 + (4 + 2 * 8) + 4 + 5 * 8 + 4

    @Test
    fun aCommandOrAVerbWithoutANumberIsRefused() {
        val layout = fixture("layout.bin")
        assertEquals(LayoutBytes.GLYPHS, layout[firstCommand].toInt())
        val unknown = layout.copyOf()
        unknown[firstCommand] = 4
        assertTrue(refusal { LayoutBytes.read(unknown) }.contains("no command has the kind 4"))

        // The filled path's first verb follows the glyphs, the rectangle, and the path's own start.
        val glyphs = 4 + 6 * 8 + 4 + 8 + 4 + 8 + 6 * 8 + 4 * 8 + 4 + 2 * 4 + 2 * 16
        val rectangle = 4 + 6 * 8 + 4 * 8
        val verb = firstCommand + glyphs + rectangle + (4 + 6 * 8) + 4 + 8 + 4 + 4
        assertEquals(LayoutBytes.MOVE, layout[verb].toInt())
        val drawn = layout.copyOf()
        drawn[verb] = 5
        assertTrue(refusal { LayoutBytes.read(drawn) }.contains("no path verb has the number 5"))

        // A count that the array has no room for is not allocated.
        val counted = layout.copyOf()
        for (index in 0 until 3) counted[1 + 5 * 8 + index] = 0x7F
        assertTrue(refusal { LayoutBytes.read(counted) }.contains("a count of"))
    }
}
