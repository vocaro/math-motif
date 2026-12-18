package com.vocaro.mathmlmotif

import com.vocaro.mathmlmotif.Support.math
import com.vocaro.mathmlmotif.Support.refused
import com.vocaro.mathmlmotif.Support.style
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Sizes are those the core gives for the same formula and font on a Mac, through its C interface. */
class LayoutTests {
    private val sum = math("<math><mn>1</mn><mo>+</mo><mn>2</mn><mo>+</mo><mn>3</mn><mo>+</mo><mn>4</mn></math>")

    @Test
    fun aFractionHasTheCoresSize() {
        val layout = MathLayout(math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>"), style())
        assertEquals(66.09f, layout.width, 0.01f)
        assertEquals(20.20f, layout.ascent, 0.01f)
        assertEquals(10.20f, layout.descent, 0.01f)
        val row = layout.rows.single()
        assertEquals(0f, row.originX, 0f)
        assertEquals(0f, row.originY, 0f)
        assertEquals(layout.width, row.width, 0f)
        assertEquals(layout.ascent, row.ascent, 0f)
        assertEquals(layout.descent, row.descent, 0f)
        assertTrue(layout.axisHeight > 0)
    }

    @Test
    fun aRadicalHasTheCoresSize() {
        val layout = MathLayout(math("<math><msqrt><mn>2</mn></msqrt><mo>=</mo><mtext>ab</mtext></math>"), style())
        assertEquals(105.06f, layout.width, 0.01f)
        assertEquals(18.60f, layout.ascent, 0.01f)
        assertEquals(4.00f, layout.descent, 0.01f)
    }

    @Test
    fun aFormulaBreaksIntoRowsThatGoDownward() {
        val layout = MathLayout(sum, style(), maximumWidth = 100f)
        assertEquals(93.33f, layout.width, 0.01f)
        assertEquals(16.00f, layout.ascent, 0.01f)
        assertEquals(27.08f, layout.descent, 0.01f)
        assertEquals(2, layout.rows.size)
        assertEquals(0f, layout.rows[0].originY, 0f)
        assertEquals(23.08f, layout.rows[1].originY, 0.01f)
        assertEquals(68.89f, layout.rows[0].width, 0.01f)
        assertEquals(20f, layout.widestUnbreakableWidth, 25f)
        assertEquals(1, MathLayout(sum, style()).rows.size)
    }

    @Test
    fun theFirstRowHasItsOwnWidth() {
        val layout = MathLayout(sum, style(), maximumWidth = 100f, firstRowMaximumWidth = 30f)
        assertTrue(layout.rows.size >= 2)
        assertTrue("${layout.rows[0].width}", layout.rows[0].width <= 30f)
        assertTrue(layout.rows[1].width > 30f)
    }

    @Test
    fun displayStyleIsTheStyles() {
        val fraction = math("<math><mfrac><mn>2</mn><mn>3</mn></mfrac></math>")
        val inline = MathLayout(fraction, style())
        val display = MathLayout(fraction, style(isDisplay = true))
        assertTrue(display.ascent + display.descent > inline.ascent + inline.descent)
        val block = MathLayout(math("""<math display="block"><mfrac><mn>2</mn><mn>3</mn></mfrac></math>"""), style())
        assertEquals(display.ascent, block.ascent, 0f)
    }

    @Test
    fun whatIsNotLaidOutIsRefusedByName() {
        assertEquals("foo", refused<MathLayoutException.Unsupported> { MathLayout(math("<math><foo/></math>"), style()) }.element)
        refused<MathLayoutException.InvalidMarkup> { MathLayout(math("<math><mfrac><mn>1</mn></mfrac></math>"), style()) }
    }

    @Test
    fun aTreeOfAHostsIsBounded() {
        var deep = MathMLNode("mn", text = "1")
        repeat(5_000) { deep = MathMLNode("mrow", children = listOf(deep)) }
        refused<MathLayoutException.LimitExceeded> { MathLayout(deep, style()) }
        // One list of children under many parents is in memory once, and the core has each element apart.
        var wide = MathMLNode("mn", text = "1")
        repeat(20) { wide = MathMLNode("mrow", children = listOf(wide, wide)) }
        refused<MathLayoutException.LimitExceeded> { MathLayout(wide, style()) }
    }

    @Test
    fun aTreeOfAHostsIsLaidOutAsAParsedOne() {
        val built = MathMLNode(
            "math",
            children = listOf(
                MathMLNode("mn", text = "1"), MathMLNode("mo", text = "+"),
                MathMLNode("mfrac", mapOf("linethickness" to "2"), listOf(MathMLNode("mn", text = "2"), MathMLNode("mn", text = "3"))),
            ),
        )
        val parsed = math("""<math><mn>1</mn><mo>+</mo><mfrac linethickness="2"><mn>2</mn><mn>3</mn></mfrac></math>""")
        assertEquals(parsed, built)
        assertEquals(MathLayout(parsed, style()).descent, MathLayout(built, style()).descent, 0f)
        assertTrue(MathLayout(built, style()).descent > 10.25f)
    }

    @Test
    fun layoutsAreMadeOnManyThreadsAtOnce() {
        val formula = math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mi>α</mi></mfrac></math>")
        val expected = MathLayout(formula, style()).width
        val widths = java.util.Collections.synchronizedList(ArrayList<Float>())
        val threads = List(8) { Thread { repeat(50) { widths.add(MathLayout(formula, style()).width) } } }
        threads.forEach(Thread::start)
        threads.forEach(Thread::join)
        assertEquals(400, widths.size)
        assertTrue(widths.all { it == expected })
    }
}
