package com.vocaro.mathmotif

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import com.vocaro.mathmotif.Support.math
import com.vocaro.mathmotif.Support.render
import com.vocaro.mathmotif.Support.style
import org.junit.Assert.*
import org.junit.Test
import java.util.concurrent.Executors

class OwnershipTests {
    @Test
    fun nodeCollectionsAndCopiesAreIndependent() {
        val attributes = mutableMapOf("mathcolor" to "red")
        val children = mutableListOf(MathMLNode("mi", text = "x"))
        val node = MathMLNode("math", attributes, children, tokenTextOffset = 1)
        val copy = node.copy()
        val hash = node.hashCode()
        attributes["mathcolor"] = "blue"
        children.clear()
        assertEquals("red", node.attributes["mathcolor"])
        assertEquals("x", node.children[0].text)
        assertEquals(hash, node.hashCode())
        assertEquals(copy, node)
        assertNull(copy.copy(tokenTextOffset = null).tokenTextOffset)
        Support.refused<UnsupportedOperationException> { (node.attributes as MutableMap<String, String>).clear() }
        Support.refused<UnsupportedOperationException> { (node.children as MutableList<MathMLNode>).clear() }
    }

    @Test
    fun rowsRetainImagesAndFontsForConcurrentDrawing() {
        val source = Bitmap.createBitmap(4, 4, Bitmap.Config.ARGB_8888)
        source.eraseColor(Color.RED)
        val image = MathImage(source)
        val node = math("<math><mi>x</mi><mi><mglyph src='a'/></mi></math>")
        val layout = MathLayout(node, style(images = MathImageProvider { image }))
        val expected = render(layout, 10f, 40f, 100, 80)
        val row = layout.rows.single()
        Support.refused<UnsupportedOperationException> { (layout.rows as MutableList<MathLayout.Row>).clear() }
        source.eraseColor(Color.BLUE)
        source.recycle()
        image.bitmap.recycle()
        val executor = Executors.newFixedThreadPool(4)
        try {
            val jobs = List(8) {
                executor.submit {
                    val result = Bitmap.createBitmap(100, 80, Bitmap.Config.ARGB_8888)
                    result.eraseColor(Color.WHITE)
                    row.draw(Canvas(result), 10f + row.originX, 40f + row.originY)
                    assertTrue(expected.sameAs(result))
                    assertEquals(node.accessibilityDescription, node.copy().accessibilityDescription)
                }
            }
            jobs.forEach { it.get() }
        } finally {
            executor.shutdownNow()
        }
    }
}
