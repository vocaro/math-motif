package com.vocaro.mathmotif

import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** [MathLayout.elementsAt], with the cases that every package's tests share. */
class ElementsAtPointTests {
    /** What the file calls an element: its `id`, or its index. */
    private fun name(element: MathLayout.Element): String = element.id ?: "#${element.index ?: ""}"

    private fun style(links: MathLinks) = MathStyle(20f, font = Support.ahem, links = links)

    @Test
    fun sharedCases() {
        val lines = Support.asset("shared-elements-at-point.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }.toList()
        assertEquals(42, lines.size)
        // Where the formula is drawn: no result depends on it.
        val originX = 7f
        val originY = 90f
        for (line in lines) {
            val fields = line.split('\t')
            assertEquals(7, fields.size)
            val (id, links, markup, anchor, place) = fields
            val layout = MathLayout(Support.math(markup), style(if (links == "off") MathLinks.OFF else MathLinks.ELEMENTS))
            var (x, y) = place.split(',').map { it.toFloat() }
            if (anchor == "-") {
                x += originX
                y += originY
            } else {
                val row = layout.rows[anchor.substringBefore(':').toInt()]
                val frame = row.elements.first { name(it) == anchor.substringAfter(':') }.frame
                x = originX + row.originX + frame.left + x * frame.width()
                y = originY + row.originY + frame.top + y * frame.height()
            }
            val found = layout.elementsAt(x, y, fields[5].toFloat(), originX, originY)
            val expected = if (fields[6] == "-") emptyList() else fields[6].split(' ')
            assertEquals(id, expected.map { it.substringBeforeLast(':') }, found.map { "${it.row}:${name(it.element)}" })
            expected.zip(found).forEach { (reference, element) -> assertEquals(id, reference.substringAfterLast(':').toFloat(), element.distance, 0.01f) }
            for (element in found) assertTrue(id, layout.rows[element.row].elements.any { it === element.element })
        }
    }

    @Test
    fun insertionLines() {
        val layout = MathLayout(Support.math("<math><mn>123</mn></math>"), style(MathLinks.CHARACTERS))
        assertEquals(listOf(0, 1, 2, 3), layout.carets.map { it.offset })
        assertEquals(1, layout.nearestCaret(17f, 90f, true, 7f, 90f))
        assertEquals(60f, layout.selectionRects(3, 0).single().width(), 0.01f)
    }

    @Test
    fun theOriginMayBeLeftOut() {
        val layout = MathLayout(Support.math("<math><mn id='a'>1</mn></math>"), style(MathLinks.OFF))
        val found = layout.elementsAt(10f, -5f).single()
        assertSame(layout.rows[0].elements[0], found.element)
        assertTrue(layout.elementsAt(10f, 5f).isEmpty())
        assertEquals(1f, layout.elementsAt(10f, 5f, 2f).single().distance, 0.01f)
    }
}
