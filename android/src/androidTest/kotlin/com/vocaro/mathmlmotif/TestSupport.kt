package com.vocaro.mathmlmotif

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.graphics.fonts.Font
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.fail
import org.junit.Assume.assumeTrue

/** What the tests share. The test app carries the Swift package's test fonts and the core's fixtures as assets. */
internal object Support {
    private val assets get() = InstrumentationRegistry.getInstrumentation().context.assets

    fun font(name: String, variations: String? = null): Font = Font.Builder(assets, name).setFontVariationSettings(variations).build()

    fun asset(name: String): ByteArray = assets.open(name).use { it.readBytes() }

    /**
     * Ahem: every glyph is a square an em wide, from 0.2 em below the baseline to 0.8 em above. It has
     * ASCII and no MATH table, so a formula of ASCII in it is laid out the same on every system.
     */
    val ahem: Font by lazy { font("Ahem.ttf") }

    /**
     * STIX Two Math, the release that macOS has, when scripts/fetch-test-fonts.sh has put it in
     * rust/target/test-fonts for the test app to carry. A test that needs it is skipped without it, and
     * fails instead in a run with `-e requireFonts true`.
     */
    fun stix(): Font {
        val name = "STIXTwoMath.otf"
        val isCarried = name in assets.list("").orEmpty()
        if (InstrumentationRegistry.getArguments().getString("requireFonts") == "true") check(isCarried) { "$name is required but is not in the test app" }
        assumeTrue(isCarried)
        return carried.getOrPut(name) { font(name) }
    }

    private val carried = HashMap<String, Font>()

    fun math(markup: String): MathMLNode = MathMLNode.parse(markup.toByteArray())

    /** A style at 20 units in Ahem, as the reference values of these tests were measured: rust/capi/examples/describe.c prints them. */
    fun style(color: Int = Color.BLACK, isDisplay: Boolean = false, images: MathImageProvider? = null) =
        MathStyle(20f, color, isDisplay, ahem, images)

    /** `layout` drawn on white with its baseline starting at (`x`, `y`). */
    fun render(layout: MathLayout, x: Float, y: Float, width: Int, height: Int): Bitmap {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(Color.WHITE)
        layout.draw(Canvas(bitmap), x, y)
        return bitmap
    }

    /** The box of the pixels that are not white, or `null` when all are. */
    fun ink(bitmap: Bitmap): Rect? {
        val pixels = IntArray(bitmap.width * bitmap.height)
        bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
        var box: Rect? = null
        for (y in 0 until bitmap.height) for (x in 0 until bitmap.width) {
            if (pixels[y * bitmap.width + x] == Color.WHITE) continue
            box = box?.apply { union(x, y, x + 1, y + 1) } ?: Rect(x, y, x + 1, y + 1)
        }
        return box
    }

    /** Whether `box` is `expected` to within a pixel: a canvas moves each glyph onto its pixel grid. */
    fun near(expected: Rect, box: Rect?): Boolean = box != null &&
        listOf(expected.left - box.left, expected.top - box.top, expected.right - box.right, expected.bottom - box.bottom).all { it in -1..1 }

    inline fun <reified Failure : Throwable> refused(work: () -> Unit): Failure {
        try {
            work()
        } catch (failure: Throwable) {
            if (failure is Failure) return failure
            throw failure
        }
        fail("expected ${Failure::class.java.simpleName}")
        throw IllegalStateException()
    }
}
