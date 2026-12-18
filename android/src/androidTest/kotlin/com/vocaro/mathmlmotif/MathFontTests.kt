package com.vocaro.mathmlmotif

import android.graphics.Bitmap
import android.graphics.Rect
import com.vocaro.mathmlmotif.Support.ink
import com.vocaro.mathmlmotif.Support.math
import com.vocaro.mathmlmotif.Support.near
import com.vocaro.mathmlmotif.Support.render
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.ceil
import kotlin.math.floor

/**
 * Formulas in STIX Two Math, whose MATH table has what Android's own fonts lack: sizes of operators,
 * fences in pieces and a radical. Sizes are those the core gives for the same font on a Mac, through
 * its C interface (rust/capi/examples/describe.c prints them).
 */
class MathFontTests {
    private fun layout(markup: String, isDisplay: Boolean = false) = MathLayout(math(markup), MathStyle(20f, isDisplay = isDisplay, font = Support.stix()))

    private fun assertSize(width: Float, ascent: Float, descent: Float, layout: MathLayout) {
        assertEquals(width, layout.width, 0.01f)
        assertEquals(ascent, layout.ascent, 0.01f)
        assertEquals(descent, layout.descent, 0.01f)
    }

    private val quadratic = "<mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac>"
    private val sum = "<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup>"
    private val column = "<mfenced><mtable>" + (1..6).joinToString("") { "<mtr><mtd><mn>$it</mn></mtd></mtr>" } + "</mtable></mfenced>"

    @Test
    fun formulasHaveTheCoresSizes() {
        assertSize(175.28f, 37.09f, 13.04f, layout("<math display='block'>$quadratic</math>"))
        assertSize(175.28f, 37.09f, 13.04f, layout("<math>$quadratic</math>", isDisplay = true))
        // Limits above and below a larger sign in display style, and beside it inline.
        assertSize(48.96f, 31.65f, 21.62f, layout("<math display='block'>$sum</math>"))
        assertSize(68.48f, 18.28f, 8.29f, layout("<math>$sum</math>"))
        // Parentheses put together of pieces.
        assertSize(29.26f, 67.67f, 57.35f, layout("<math>$column</math>"))
    }

    @Test
    fun everythingDrawnIsInTheLayoutsBox() {
        for (markup in listOf(quadratic, sum, column)) {
            val layout = layout("<math display='block'>$markup</math>")
            val x = 10f
            val y = 10f + ceil(layout.ascent)
            val box = ink(render(layout, x, y, ceil(layout.width).toInt() + 20, ceil(layout.ascent + layout.descent).toInt() + 20))!!
            val whole = Rect(floor(x).toInt(), floor(y - layout.ascent).toInt(), ceil(x + layout.width).toInt(), ceil(y + layout.descent).toInt())
            assertTrue("$markup: $box, not $whole", Rect(whole).apply { inset(-2, -2) }.contains(box))
            assertTrue("$markup: $box, not $whole", box.width() > whole.width() - 6 && box.height() > whole.height() - 6)
        }
    }

    /**
     * A radical's sign is 15.88 wide with its bar after it, and where formulas run right to left it
     * is drawn mirrored after its bar, which starts at the left edge.
     */
    @Test
    fun aRadicalIsMirroredWhereFormulasRunRightToLeft() {
        fun sign(direction: String): Rect? {
            val layout = layout("<math dir='$direction'><msqrt><mspace width='1em'/></msqrt></math>")
            assertSize(35.88f, 14.96f, 10.34f, layout)
            val bitmap = render(layout, 10f, 30f, 60, 50)
            // The bar is 12.04 above the baseline and 1.36 thick: below it there is only the sign.
            return ink(Bitmap.createBitmap(bitmap, 0, 30 - 10, 60, 50 - 20))?.apply { offset(0, 20) }
        }
        val left = sign("ltr")!!
        val right = sign("rtl")!!
        assertTrue("$left", left.left >= 9 && left.right <= 10 + 17)
        assertTrue("$right", right.left >= 10 + 19 && right.right <= 10 + 37)
        // The same shape, turned around in the formula's 35.88.
        val mirrored = Rect(10 + 36 - (left.right - 10), left.top, 10 + 36 - (left.left - 10), left.bottom)
        assertTrue("$right, not $mirrored", near(mirrored, right))
    }
}
