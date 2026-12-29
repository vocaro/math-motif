package com.vocaro.mathmotif

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import com.vocaro.mathmotif.Support.math
import com.vocaro.mathmotif.Support.render
import com.vocaro.mathmotif.Support.style
import org.junit.Assert.*
import org.junit.Test
import java.lang.ref.WeakReference
import java.util.Locale
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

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

    /** A vocabulary that refers to the catalog it is in. */
    private class Circular(private val base: MathVocabulary = MathBuiltInVocabulary("en")) : MathVocabulary by base {
        override val language = "tlh"
        var catalog: MathVocabularyCatalog? = null
        var onCompose: () -> Unit = {}

        override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String {
            onCompose()
            return base.compose(phrase, parts, number, flag)
        }
    }

    private val klingon = Locale.forLanguageTag("tlh")
    private val square = math("<math><msup><mi>x</mi><mn>2</mn></msup></math>")

    /** Collects garbage until `isDone`, for as long as a busy device may take. */
    private fun collectUntil(isDone: () -> Boolean): Boolean {
        repeat(600) {
            if (isDone()) return true
            Runtime.getRuntime().gc()
            Thread.sleep(50)
        }
        return isDone()
    }

    // Functions of their own, so that no frame of the test's refers to what they make.
    private fun droppedCatalog(): Pair<WeakReference<Circular>, WeakReference<MathVocabularyCatalog>> {
        val vocabulary = Circular()
        val catalog = MathVocabularyCatalog(listOf(vocabulary))
        vocabulary.catalog = catalog
        assertEquals("tlh", square.accessibilityDescription(klingon, catalog).language)
        return WeakReference(vocabulary) to WeakReference(catalog)
    }

    private fun droppedOwner(latch: CountDownLatch) {
        Owned.by(Any()) { latch.countDown() }
    }

    @Test
    fun aVocabularyThatRefersToItsCatalogIsCollected() {
        val (vocabulary, catalog) = droppedCatalog()
        assertTrue("the vocabulary is still there", collectUntil { vocabulary.get() == null })
        assertTrue("the catalog is still there", collectUntil { catalog.get() == null })
    }

    @Test
    fun whatAnObjectOwnsIsFreedWithoutAnotherOwner() {
        val latch = CountDownLatch(1)
        droppedOwner(latch)
        assertTrue(collectUntil { latch.count == 0L })
    }

    @Test
    fun whatIsFreedByHandIsFreedOnce() {
        var count = 0
        val owned = Owned.by(this) { count++ }
        repeat(2) { owned.free() }
        assertEquals(1, count)
    }

    /** The core has only weak references to the vocabularies, which nothing but the catalog holds here. */
    @Test
    fun aCatalogHoldsItsVocabularies() {
        val catalog = MathVocabularyCatalog(listOf(Circular()))
        val dropped = WeakReference(Any())
        assertTrue(collectUntil { dropped.get() == null })
        assertEquals(MathReading("x squared", "tlh"), square.accessibilityDescription(klingon, catalog))
    }

    @Test
    fun aClosedCatalogIsNotReadWith() {
        val catalog = MathVocabularyCatalog(listOf(Circular()))
        catalog.use { assertEquals("x squared", square.accessibilityDescription(klingon, it).text) }
        catalog.close()
        Support.refused<IllegalStateException> { square.accessibilityDescription(klingon, catalog) }
        assertEquals("tlh", catalog.languages.first())
        // One of the built-in vocabularies alone owns nothing, and everything reads with the standard one.
        MathVocabularyCatalog.standard.close()
        assertEquals("x squared", square.accessibilityDescription)
    }

    @Test
    fun aCatalogClosedDuringAReadingIsReadWithToTheEnd() {
        val vocabulary = Circular()
        val catalog = MathVocabularyCatalog(listOf(vocabulary))
        vocabulary.onCompose = { catalog.close() }
        assertEquals(MathReading("x squared", "tlh"), square.accessibilityDescription(klingon, catalog))
        Support.refused<IllegalStateException> { square.accessibilityDescription(klingon, catalog) }

        // On another thread, while this one's reading waits in the vocabulary.
        val other = Circular()
        val shared = MathVocabularyCatalog(listOf(other))
        val (begun, closed) = CountDownLatch(1) to CountDownLatch(1)
        other.onCompose = {
            begun.countDown()
            assertTrue(closed.await(60, TimeUnit.SECONDS))
        }
        val closer = Thread {
            begun.await(60, TimeUnit.SECONDS)
            shared.close()
            closed.countDown()
        }
        closer.start()
        assertEquals("x squared", square.accessibilityDescription(klingon, shared).text)
        closer.join()
    }

    @Test
    fun equalSettingsOfAFontHaveEqualKeys() {
        fun settings(vararg axes: Pair<String, Float>) = FontKey.settings(axes.map { (tag, value) -> FontVariationAxis(tag, value) })
        assertEquals(settings("wght" to 400f, "wdth" to 0f), settings("wdth" to -0f, "wght" to 400f))
        assertEquals(settings(), settings("wght" to Float.NaN, "wdth" to Float.POSITIVE_INFINITY))
        assertNotEquals(settings("wght" to 400f), settings("wght" to 401f))
    }

    // The bytes of a font of the test's own, whose source no other has.
    private fun ownFont(): Font = Font.Builder(Support.ahem.buffer).build()

    @Test
    fun theFontNotUsedForTheLongestGoesFirst() {
        MathLayout.emptyFontCache()
        val fonts = List(17) { ownFont() }
        val made = fonts.take(16).map { Fonts.with(it)!! }
        assertSame(made[0], Fonts.with(fonts[0]))
        Fonts.with(fonts[16])
        assertSame(made[0], Fonts.with(fonts[0]))
        assertSame(made[2], Fonts.with(fonts[2]))
        assertNotSame(made[1], Fonts.with(fonts[1]))
    }

    private fun isThere(reference: WeakReference<*>): Boolean = reference.get() != null

    private fun droppedObject() = WeakReference(Any())

    /** The cache's fonts for a font of the test's own, a layout with them, and what they fall back to. */
    private fun droppedFonts(font: Font): Pair<WeakReference<Fonts>, MathLayout> {
        val layout = MathLayout(math("<math><mn>1</mn><mi>\u05D0</mi></math>"), Support.style().copy(font = font))
        return WeakReference(Fonts.with(font)!!) to layout
    }

    @Test
    fun anEmptiedCacheLetsGoOfItsFontsAndALayoutKeepsItsOwn() {
        val font = ownFont()
        val (fonts, layout) = droppedFonts(font)
        val expected = render(layout, 10f, 40f, 100, 80)
        val dropped = droppedObject()
        assertTrue("nothing is collected", collectUntil { dropped.get() == null })
        assertTrue("the cache does not keep the fonts", isThere(fonts))
        MathLayout.emptyFontCache()
        assertTrue("the fonts are still there", collectUntil { fonts.get() == null })
        assertTrue(expected.sameAs(render(layout, 10f, 40f, 100, 80)))
        assertEquals(layout.width, droppedFonts(font).second.width, 0f)
    }

    @Test
    fun theFontCacheIsEmptiedWhileOthersLayOut() {
        val node = math("<math><mn>1</mn><mo>+</mo><mi>\u05D0</mi></math>")
        val expected = MathLayout(node, style()).width
        val executor = Executors.newFixedThreadPool(4)
        try {
            val jobs = List(4) { executor.submit { repeat(50) { assertEquals(expected, MathLayout(node, style()).width, 0f) } } }
            while (jobs.any { !it.isDone }) {
                MathLayout.emptyFontCache()
                Thread.sleep(1)
            }
            jobs.forEach { it.get() }
        } finally {
            executor.shutdownNow()
        }
    }

    /** Neither object is what the package gives the core, so each callback throws. */
    @Test
    fun anExceptionOfAFontCallbackReachesTheCallerOfLayout() {
        fun layout(markup: String, face: Long, fallback: Any) {
            val fonts = Native.fontsNew(face, fallback)
            try {
                Tree.handed(math(markup)) {
                    Native.layout(it, fonts, 20.0, Color.BLACK, false, true, 0.0, emptyArray(), DoubleArray(0), Double.POSITIVE_INFINITY, Double.NaN, 0, null, null)
                }
            } finally {
                Native.fontsFree(fonts)
            }
        }
        val buffer = Support.ahem.buffer
        val plain = Native.faceNew(buffer, 0, IntArray(0), DoubleArray(0), null)
        val measured = Native.faceNew(buffer, 0, IntArray(0), DoubleArray(0), Any())
        try {
            layout("<math><mn>1</mn></math>", plain, Any())
            Support.refused<ClassCastException> { layout("<math><mi>\u05D0</mi></math>", plain, Any()) }
            Support.refused<ClassCastException> { layout("<math><mn>1</mn></math>", measured, FontLibrary()) }
        } finally {
            Native.faceRelease(plain)
            Native.faceRelease(measured)
        }
    }
}
