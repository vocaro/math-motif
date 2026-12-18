package com.vocaro.mathmlmotif

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Rect
import android.util.SizeF
import com.vocaro.mathmlmotif.Support.ink
import com.vocaro.mathmlmotif.Support.math
import com.vocaro.mathmlmotif.Support.near
import com.vocaro.mathmlmotif.Support.render
import com.vocaro.mathmlmotif.Support.style
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.ceil
import kotlin.math.floor

class DrawingTests {
    /** Ahem's glyph at 20 units is a square from 16 above the baseline to 4 below. */
    @Test
    fun aGlyphIsDrawnWhereTheLayoutSays() {
        val layout = MathLayout(math("<math><mn>1</mn></math>"), style())
        assertEquals(20f, layout.width, 0.01f)
        assertEquals(16f, layout.ascent, 0.01f)
        assertEquals(4f, layout.descent, 0.01f)
        val bitmap = render(layout, 10f, 30f, 60, 60)
        assertEquals(Rect(10, 14, 30, 34), ink(bitmap))
        assertEquals(Color.BLACK, bitmap.getPixel(20, 24))
        assertEquals(Color.BLACK, bitmap.getPixel(10, 14))
        assertEquals(Color.BLACK, bitmap.getPixel(29, 33))
    }

    @Test
    fun aRowAloneIsDrawnFromItsOwnBaseline() {
        val layout = MathLayout(math("<math><mn>1</mn><mo>+</mo><mn>2</mn><mo>+</mo><mn>3</mn><mo>+</mo><mn>4</mn></math>"), style(), 100f)
        // Both rows: the second is 23.08 below the first.
        val both = ink(render(layout, 10f, 30f, 120, 80))
        assertTrue("$both", near(Rect(10, 14, 104, 58), both))
        val bitmap = Bitmap.createBitmap(120, 80, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(Color.WHITE)
        layout.rows[1].draw(android.graphics.Canvas(bitmap), 10f, 30f)
        assertTrue("${ink(bitmap)}", near(Rect(10, 14, 104, 34), ink(bitmap)))
    }

    /** The rule is 0.8 thick from 4.6 above the baseline, the numerator's square is above it and the denominator's below. */
    @Test
    fun aFractionsRuleAndPartsAreWhereTheCorePutsThem() {
        val layout = MathLayout(math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>"), style())
        val bitmap = render(layout, 0f, 40f, 80, 60)
        // The fraction starts at 50.49, 14 wide.
        assertEquals(Color.BLACK, bitmap.getPixel(57, 40 - 13))
        assertEquals(Color.BLACK, bitmap.getPixel(57, 40 + 3))
        assertTrue(bitmap.getPixel(57, 40 - 5) != Color.WHITE)
        // Between the operator and the fraction there is nothing.
        assertEquals(Color.WHITE, bitmap.getPixel(47, 40 - 5))
        val box = ink(bitmap)!!
        assertTrue("$box", near(Rect(50, floor(40 - layout.ascent).toInt(), 65, ceil(40 + layout.descent).toInt()), Rect(50, box.top, 65, box.bottom)))
    }

    @Test
    fun aRadicalIsStrokedBesideItsRadicand() {
        val layout = MathLayout(math("<math><msqrt><mn>2</mn></msqrt></math>"), style())
        val bitmap = render(layout, 5f, 30f, 60, 50)
        // The radicand's square starts 13.94 in; the sign is drawn left of it, and its bar above.
        assertNotNull(ink(Bitmap.createBitmap(bitmap, 0, 0, 5 + 13, 50)))
        assertTrue(bitmap.getPixel(5 + 24, 30 - 18) != Color.WHITE)
        assertEquals(Color.BLACK, bitmap.getPixel(5 + 24, 30 - 8))
    }

    @Test
    fun everythingDrawnIsInTheLayoutsBox() {
        val formulas = listOf(
            "<math><mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac></math>",
            "<math display='block'><munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup></math>",
            "<math><mfenced open='[' close=']'><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></mfenced></math>",
            "<math dir='rtl'><msqrt><mn>2</mn></msqrt><mo>+</mo><mfrac bevelled='true'><mn>1</mn><mn>2</mn></mfrac></math>",
            "<math><menclose notation='circle updiagonalstrike'><mn>12</mn></menclose><mover><mi>A</mi><mo>→</mo></mover></math>",
        )
        for (markup in formulas) {
            // The system's math font.
            val layout = MathLayout(math(markup), MathStyle(28f))
            assertTrue(markup, layout.width > 0 && layout.ascent > 0)
            val x = 20f
            val y = 20f + ceil(layout.ascent)
            val bitmap = render(layout, x, y, ceil(layout.width).toInt() + 40, ceil(layout.ascent + layout.descent).toInt() + 40)
            val box = ink(bitmap)
            assertNotNull(markup, box)
            // A canvas moves each glyph onto its pixel grid.
            val allowed = Rect(floor(x).toInt() - 2, floor(y - layout.ascent).toInt() - 2, ceil(x + layout.width).toInt() + 2, ceil(y + layout.descent).toInt() + 2)
            assertTrue("$markup: $box outside $allowed", allowed.contains(box!!))
            // And it fills most of the box.
            assertTrue("$markup: $box in $allowed", box.width() > 0.8f * layout.width && box.height() > 0.7f * (layout.ascent + layout.descent))
        }
    }

    @Test
    fun colorsAreTheStylesAndTheMarkups() {
        val layout = MathLayout(math("""<math><mn>1</mn><mn mathcolor="#00ff00">2</mn><mn mathbackground="blue" mathcolor="#ff000080">3</mn></math>"""), style(Color.RED))
        val bitmap = render(layout, 0f, 20f, 60, 30)
        assertEquals(Color.RED, bitmap.getPixel(10, 10))
        assertEquals(Color.GREEN, bitmap.getPixel(30, 10))
        // Half a red over blue.
        val mixed = bitmap.getPixel(50, 10)
        assertEquals(128f, Color.red(mixed).toFloat(), 2f)
        assertEquals(127f, Color.blue(mixed).toFloat(), 2f)
        assertEquals(0, Color.green(mixed))
    }

    @Test
    fun anImageIsAskedForOnceAndDrawnAtItsSize() {
        val picture = Bitmap.createBitmap(40, 20, Bitmap.Config.ARGB_8888)
        picture.eraseColor(Color.BLUE)
        val asked = ArrayList<String>()
        val provider = MathImageProvider { source ->
            asked.add(source)
            if (source == "blue") MathImage(picture, scale = 4f) else null
        }
        val markup = """<math><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="none" alt="1"/></mi></math>"""
        val layout = MathLayout(math(markup), style(images = provider))
        assertEquals(listOf("blue", "none"), asked)
        val bitmap = render(layout, 0f, 30f, 100, 50)
        // The first image is 10 by 5 on the baseline.
        assertEquals(Color.BLUE, bitmap.getPixel(5, 27))
        assertEquals(Color.WHITE, bitmap.getPixel(5, 20))
        // The one that is missing is its `alt` text, in the style's color.
        assertEquals(Color.BLACK, bitmap.getPixel(ink(bitmap)!!.right - 5, 25))
        // Without a provider all three are squares of `alt` text.
        assertEquals(60f, MathLayout(math(markup), style()).width, 0.01f)
        assertEquals(40f, layout.width, 0.01f)
    }

    @Test
    fun anImageHasTheSizeItIsGiven() {
        val picture = Bitmap.createBitmap(40, 20, Bitmap.Config.ARGB_8888)
        assertEquals(SizeF(40f, 20f), MathImage(picture).logicalSize)
        assertEquals(SizeF(20f, 10f), MathImage(picture, scale = 2f).logicalSize)
        assertEquals(SizeF(40f, 20f), MathImage(picture, scale = 0f).logicalSize)
        assertEquals(SizeF(40f, 20f), MathImage(picture, scale = Float.NaN).logicalSize)
        assertEquals(SizeF(12f, 18f), MathImage(picture, SizeF(12f, 18f)).logicalSize)
        assertEquals(SizeF(40f, 20f), MathImage(picture, SizeF(0f, 18f)).logicalSize)
        val measured = MathImage(picture, scale = 2f, MathImageStretchDirection.HORIZONTAL, italicCorrection = 3f, topAccentAttachment = 30f)
        assertEquals(3f, measured.italicCorrection)
        assertNull(measured.topAccentAttachment)
    }

    /** An image that is only alpha is a shape, filled with its token's color. */
    @Test
    fun aMaskTakesItsTokensColor() {
        val mask = Bitmap.createBitmap(20, 20, Bitmap.Config.ALPHA_8)
        mask.eraseColor(Color.BLACK)
        val layout = MathLayout(math("""<math><mi mathcolor="red"><mglyph src="m" alt="m"/></mi></math>"""), style(images = { MathImage(mask) }))
        assertEquals(Color.RED, render(layout, 0f, 30f, 40, 40).getPixel(10, 20))
    }
}
