package com.vocaro.mathmotif

import android.graphics.Bitmap
import android.graphics.Canvas
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** [MathStyle.links], [MathLayout.Row.links] and [MathSource]: from what is drawn to its element and its markup. */
class SourceLinkTests {
    /** The core is not handed the `annotation`, and the second `mi` keeps its place all the same. */
    private val markup = "<math><semantics><mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac><annotation>t</annotation></semantics>" +
        "<mi>\u00E9\uD835\uDD38x</mi><mphantom><mi>y</mi></mphantom></math>"
    private val letter = "\uD835\uDD38"

    private fun part(markup: String, range: MathTextRange?): String = range?.let { markup.substring(it.start, it.end) } ?: "none"

    /** What each link's element or text is in the markup. */
    private fun drawn(source: MathSource, markup: String, links: MathLinks): List<String> =
        MathLayout(source.node, MathStyle(20f, links = links)).rows.single().links.map { link ->
            val range = link.text?.let { source.textRange(link.element, it) } ?: source.elementRange(link.element)
            "${link.element}:${part(markup, range)}"
        }

    @Test
    fun aGlyphLeadsToItsCharactersInTheMarkup() {
        val source = MathSource.parse(markup.toByteArray())
        val fraction = "<mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac>"
        assertEquals(setOf("3:&#xE9;", "3:&amp;", "4:2", "2:$fraction", "6:\u00E9", "6:$letter", "6:x"), drawn(source, markup, MathLinks.CHARACTERS).toSet())
        assertEquals(
            setOf("3:<mi>&#xE9;&amp;</mi>", "4:<mn>2</mn>", "2:$fraction", "6:<mi>\u00E9${letter}x</mi>"),
            drawn(source, markup, MathLinks.ELEMENTS).toSet(),
        )
        assertTrue(drawn(source, markup, MathLinks.OFF).isEmpty())
        assertEquals(MathMLNode.parse(markup.toByteArray()), source.node)
    }

    @Test
    fun latexLeadsToItsCommands() {
        val latex = "\\frac{\u00E9$letter}{\\alpha}+\\sqrt{x}"
        val source = MathSource.parseLatex(latex)
        val links = drawn(source, latex, MathLinks.CHARACTERS).map { it.substringAfter(':') }.toSet()
        assertEquals(setOf("\u00E9", letter, "\\alpha", "\\frac{\u00E9$letter}{\\alpha}", "+", "x", "\\sqrt{x}"), links)
        assertEquals(MathMLNode.parseLatex(latex), source.node)
    }

    @Test
    fun everyElementHasItsBox() {
        val root = MathMLNode.parse(markup.toByteArray())
        val row = MathLayout(root, MathStyle(20f, links = MathLinks.ELEMENTS)).rows.single()
        // The annotation is not drawn, and nor is what the phantom holds.
        assertEquals(listOf(0, 1, 2, 3, 4, 6, 7), row.elements.map { it.index })
        for (link in row.links) {
            val boxes = row.elements.filter { it.index == link.element }.map { it.frame.apply { inset(-0.01f, -0.01f) } }
            assertTrue("${link.element} ${link.frame} in $boxes", boxes.any { it.contains(link.frame) })
        }
        assertTrue(MathLayout(root, MathStyle(20f)).rows.single().elements.isEmpty())
        val marked = MathLayout(MathMLNode.parse("<math><mi id='a'>x</mi></math>".toByteArray()), MathStyle(20f)).rows.single().elements.single()
        assertEquals("a", marked.id)
        assertNull(marked.index)
    }

    @Test
    fun aDrawingIsTheSameWithEachSetting() {
        val root = MathMLNode.parse("<math><mfrac><mi>a</mi><msqrt><mi>b</mi></msqrt></mfrac><mo>(</mo><mtext>fi</mtext></math>".toByteArray())
        fun pixels(links: MathLinks): List<Int> {
            val bitmap = Bitmap.createBitmap(200, 120, Bitmap.Config.ARGB_8888)
            MathLayout(root, MathStyle(20f, links = links)).draw(Canvas(bitmap), 10f, 60f)
            return IntArray(200 * 120).also { bitmap.getPixels(it, 0, 200, 0, 0, 200, 120) }.toList()
        }
        val off = pixels(MathLinks.OFF)
        assertTrue(off.any { it != 0 })
        assertEquals(off, pixels(MathLinks.ELEMENTS))
        assertEquals(off, pixels(MathLinks.CHARACTERS))
    }

    @Test
    fun aFaultHasItsPlace() {
        val unknown = assertThrows(MathSourceException::class.java) { MathSource.parseLatex("\u00E9$letter\\nothing") }
        assertEquals(3, unknown.offset)
        assertEquals("\\nothing", (unknown.error as MathLayoutException.Unsupported).element)
        val undecoded = assertThrows(MathSourceException::class.java) {
            MathSource.parse("<?xml version='1.0' encoding='none-such'?><math/>".toByteArray())
        }
        assertNull(undecoded.offset)
        assertEquals("encoding", (undecoded.error as MathLayoutException.InvalidMarkup).reason)
    }

    @Test
    fun whatIsNoElementHasNoRange() {
        val source = MathSource.parse(markup.toByteArray())
        assertNull(source.elementRange(-1))
        assertNull(source.elementRange(9))
        assertNull(source.textRange(0, MathTextRange(0, 1)))
        assertNull(source.textRange(6, MathTextRange(-1, 1)))
        assertEquals(MathTextRange(0, markup.length), source.elementRange(0))
    }

    /** More than the core counts of what is not offered: the layout says so, and does not walk it all. */
    @Test
    fun aTreeWithTooMuchThatIsNotDrawnIsPastABound() {
        var wide = MathMLNode("p")
        repeat(40) { wide = MathMLNode("p", children = listOf(wide, wide)) }
        val annotation = MathMLNode("annotation-xml", children = listOf(wide))
        val root = MathMLNode("math", children = listOf(MathMLNode("semantics", children = listOf(MathMLNode("mi", text = "x"), annotation))))
        assertEquals(1, MathLayout(root, MathStyle(20f)).rows.size)
        val refusal = assertThrows(MathLayoutException.LimitExceeded::class.java) { MathLayout(root, MathStyle(20f, links = MathLinks.ELEMENTS)) }
        assertEquals(MathLimit.NODES, refusal.limit)
    }
}
