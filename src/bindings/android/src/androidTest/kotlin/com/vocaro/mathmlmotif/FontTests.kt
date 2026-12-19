package com.vocaro.mathmlmotif

import android.graphics.Color
import com.vocaro.mathmlmotif.Support.ink
import com.vocaro.mathmlmotif.Support.math
import com.vocaro.mathmlmotif.Support.render
import com.vocaro.mathmlmotif.Support.style
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FontTests {
    /** A device's maker may add a math font; Android itself has none, and then the system's serif lays out. */
    @Test
    fun aStyleWithoutAFontTakesTheSystems() {
        val font = FontLibrary.mathFont
        assertNotNull(font)
        val tables = FontTables.of(font!!)!!
        assertTrue("${font.file}", tables.has("MATH") || font.file?.name?.contains("Serif") == true)
        val layout = MathLayout(math("<math><msqrt><mfrac><mn>1</mn><mn>2</mn></mfrac></msqrt></math>"), MathStyle(20f))
        assertTrue(layout.width > 0 && layout.ascent > 10)
    }

    @Test
    fun aFontsTablesAreFound() {
        val tables = FontTables.of(Support.ahem)!!
        assertTrue(tables.has("cmap") && tables.has("head") && !tables.has("MATH"))
        assertEquals(1000, tables.unitsPerEm)
        assertEquals(0x77676874, FontTables.tag("wght"))
    }

    /** Ahem has no Greek. The system's font for it has letters narrower than Ahem's squares. */
    @Test
    fun aCharacterTheFontLacksIsTheSystems() {
        val layout = MathLayout(math("<math><mtext>α</mtext></math>"), style())
        assertTrue("${layout.width}", layout.width > 5 && layout.width < 16)
        val box = ink(render(layout, 10f, 30f, 60, 60))!!
        assertTrue("$box", box.left >= 9 && box.right <= 27 && box.top >= 14 && box.bottom <= 32)
        // No font has a noncharacter, so the math font draws its own box for it.
        val noncharacter = MathMLNode("math", children = listOf(MathMLNode("mtext", text = "\uFFFF")))
        assertEquals(20f, MathLayout(noncharacter, style()).width, 0.01f)
    }

    @Test
    fun textOfOtherScriptsIsDrawn() {
        for (text in listOf("数学", "שלום", "مرحبا", "😀")) {
            val layout = MathLayout(math("<math><mtext>$text</mtext></math>"), style())
            assertTrue(text, layout.width > 10)
            val bitmap = render(layout, 10f, 40f, 140, 70)
            val box = ink(bitmap)
            assertNotNull(text, box)
            assertTrue("$text: $box, ${layout.width}", box!!.left >= 8 && box.right <= 12 + layout.width && box.width() > 0.5f * layout.width)
        }
    }

    /** Pictures have no outlines for the core to measure, so Android measures them. */
    @Test
    fun anEmojiHasInkAndColor() {
        val layout = MathLayout(math("<math><mtext>😀</mtext></math>"), style())
        assertTrue("${layout.ascent}", layout.ascent > 10 && layout.ascent < 30)
        val bitmap = render(layout, 10f, 40f, 60, 60)
        val box = ink(bitmap)!!
        val center = bitmap.getPixel(box.centerX(), box.centerY() - box.height() / 4)
        assertTrue(Color.red(center) != Color.blue(center))
    }

    /**
     * The core goes on with a stack of its own where the thread's has little left, and asks for fonts
     * from there. ART does not take a call into Java from such a stack, so the JNI layer makes it on
     * a thread of its own.
     */
    @Test
    fun aThreadWithLittleStackLaysOutTheSame() {
        var formula = "<mtext>α</mtext>"
        repeat(25) { formula = "<msqrt><mfrac><mn>1</mn>$formula</mfrac></msqrt>" }
        val node = math("<math>$formula</math>")
        val expected = MathLayout(node, style())
        var small: MathLayout? = null
        var failure: Throwable? = null
        val thread = Thread(null, {
            try {
                small = MathLayout(node, style())
            } catch (thrown: Throwable) {
                failure = thrown
            }
        }, "little stack", 128 shl 10)
        thread.start()
        thread.join()
        failure?.let { throw it }
        assertEquals(expected.width, small!!.width, 0f)
        assertEquals(expected.descent, small!!.descent, 0f)
        // With α as Ahem's own square it would be wider.
        val square = MathLayout(math("<math>${formula.replace("α", "a")}</math>"), style())
        assertNotEquals(square.width, small!!.width)
    }

    @Test
    fun aFontsVariationsAreTheLayouts() {
        val markup = math("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>")
        val light = MathLayout(markup, MathStyle(20f, font = Support.font("MathMLVariationTest.ttf", "'wght' 400")))
        val bold = MathLayout(markup, MathStyle(20f, font = Support.font("MathMLVariationTest.ttf", "'wght' 900")))
        // The font's AxisHeight is 200 units of its 1000, and 400 more at its greatest weight.
        assertEquals(4f, light.axisHeight, 0.01f)
        assertEquals(12f, bold.axisHeight, 0.01f)
    }

    @Test
    fun aGlyphOfAFontThatIsNotInstalledIsItsText() {
        val layout = MathLayout(math("""<math><mi><mglyph fontfamily="No Such Font" index="3" alt="ab"/></mi></math>"""), style())
        assertEquals(40f, layout.width, 0.01f)
    }
}
