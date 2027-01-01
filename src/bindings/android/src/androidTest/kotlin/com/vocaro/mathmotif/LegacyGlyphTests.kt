package com.vocaro.mathmotif

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.fonts.Font
import android.graphics.fonts.FontStyle
import android.graphics.text.TextRunShaper
import com.vocaro.mathmotif.Support.math
import com.vocaro.mathmotif.Support.render
import com.vocaro.mathmotif.Support.style
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Direct Android shaping and drawing of the installed serif are the oracle for its glyphs. An index is a character code. */
class LegacyGlyphTests {
    private val index = 'O'.code

    private fun paint() = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        hinting = Paint.HINTING_OFF
        textSize = 20f
        color = Color.BLACK
    }

    private fun serif(traits: Int = Typeface.NORMAL): Pair<Font, Int> {
        val paint = paint().apply { typeface = Typeface.create(Typeface.SERIF, traits) }
        val shaped = TextRunShaper.shapeTextRun("O", 0, 1, 0, 1, 0f, 0f, false, paint)
        assertEquals(1, shaped.glyphCount())
        val glyph = shaped.getGlyphId(0)
        assertNotEquals(0, glyph)
        assertNotEquals('O'.code, glyph)
        return shaped.getFont(0) to glyph
    }

    private fun layout(name: String, index: String, variant: String = "normal") = MathLayout(
        math("""<math><mstyle mathvariant="$variant"><mi><mglyph fontfamily="$name" index="$index" alt="fallback"/></mi></mstyle></math>"""), style(),
    )

    private fun assertGlyph(font: Font, glyph: Int, layout: MathLayout) {
        val paint = paint()
        val bounds = RectF()
        // Android rounds measured outlines to pixels. Measure at 100 times the requested size
        // before scaling back, to compare with the core's unrounded design-unit geometry.
        val measuringPaint = paint().apply { textSize *= 100 }
        val advance = font.getGlyphBounds(glyph, measuringPaint, bounds) / 100
        val left = (-bounds.left / 100).coerceAtLeast(0f)
        assertEquals(maxOf(advance, bounds.right / 100) + left, layout.width, 0.5f)
        assertEquals(-bounds.top / 100, layout.ascent, 0.5f)
        assertEquals((bounds.bottom / 100).coerceAtLeast(0f), layout.descent, 0.5f)
        val expected = Bitmap.createBitmap(80, 80, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.WHITE) }
        Canvas(expected).drawGlyphs(intArrayOf(glyph), 0, floatArrayOf(20f + left, 40f), 0, 1, font, paint)
        val actual = render(layout, 20f, 40f, 80, 80)
        assertTrue("${font.file} ${font.style}: expected ink ${Support.ink(expected)}, actual ink ${Support.ink(actual)}", expected.sameAs(actual))
        assertTrue(Support.ink(actual) != null)
    }

    @Test
    fun namesInAnyCaseAliasesAndQuotesDrawTheRequestedCharacter() {
        val (font, glyph) = serif()
        val names = FontTables.of(font)!!.names()!!
        val postScript = names.postScript.first()
        assertEquals(font.ttcIndex, Native.fontIndexNamed(font.buffer, postScript))
        for (name in listOf(postScript, postScript.uppercase(), names.full.first(), names.families.first(), names.families.first().lowercase(), "'$postScript'", "&quot;$postScript&quot;")) {
            assertGlyph(font, glyph, layout(name, " +00$index "))
        }
    }

    @Test
    fun inheritedTraitsSelectFacesOfTheRequestedFamily() {
        val (regular, glyph) = serif()
        val names = FontTables.of(regular)!!.names()!!
        val name = names.postScript.first()
        val library = FontLibrary()
        for ((variant, traits) in listOf("bold" to Typeface.BOLD, "italic" to Typeface.ITALIC, "bold-italic" to Typeface.BOLD_ITALIC)) {
            val (expected, styled) = serif(traits)
            val expectedNames = FontTables.of(expected)!!.names()!!
            assertTrue(expectedNames.families.any(names.families::contains))
            assertNotEquals(FontKey(regular), FontKey(expected))
            val chosen = library.font(library.faceNamed(name, traits and Typeface.BOLD != 0, traits and Typeface.ITALIC != 0))!!
            assertEquals(variant, FontKey(expected), FontKey(chosen))
            // The inherited style changes the face, not the character.
            assertGlyph(expected, styled, layout(name, index.toString(), variant))
            assertGlyph(expected, styled, layout(names.families.first(), index.toString(), variant))
        }
        // A previous bold/italic lookup cannot replace the regular entry in the name cache.
        assertGlyph(regular, glyph, layout(name, index.toString()))
    }

    /** The cases that the core and the Swift package run too. */
    @Test
    fun sharedCasesChooseTheirFaces() {
        val lines = Support.asset("shared-named-faces.tsv").toString(Charsets.UTF_8).trimEnd().lines()
        assertEquals(24, lines.size)
        for (line in lines) {
            val (id, faces, name, asked, chosen) = line.split('\t')
            val family = faces.split(' ').map { face ->
                val (weight, width, slope) = face.split('/')
                FaceStyle(weight.toFloat(), width.toFloat(), slope == "italic")
            }
            val named = if (name == "family") FaceStyle.plainest(family)!! else name.toInt()
            assertEquals(id, chosen.toInt(), FaceStyle.styled(family, family[named], "bold" in asked, "italic" in asked) ?: named)
        }
        assertEquals(null, FaceStyle.plainest(emptyList()))
    }

    @Test
    fun namesInAnotherCaseAreOfTheSameFont() {
        val library = FontLibrary()
        val names = FontTables.of(serif().first)!!.names()!!
        for (name in listOf(names.postScript.first(), names.full.first(), names.families.first())) {
            val (regular, bold) = listOf(false, true).map { library.faceNamed(name, it, false) }
            assertNotEquals(0L, regular)
            for (other in listOf(name.lowercase(), name.uppercase())) {
                assertEquals(other, regular, library.faceNamed(other, false, false))
                assertEquals(other, bold, library.faceNamed(other, true, false))
            }
        }
    }

    /** Roboto and Roboto Condensed are instances of one file with the same names, which Android lists at one weight. */
    @Test
    fun aVariableFontsStylesAreThoseOfItsAxes() {
        val library = FontLibrary()
        val pictures = ArrayList<Bitmap>()
        for (bold in listOf(false, true)) {
            for (italic in listOf(false, true)) {
                val face = library.faceNamed("Roboto", bold, italic)
                val font = library.font(face)!!
                assertEquals(100f, font.axes.orEmpty().firstOrNull { it.tag == "wdth" }?.styleValue ?: 100f)
                assertEquals(if (bold) 700 else 400, font.style.weight)
                assertEquals(if (italic) FontStyle.FONT_SLANT_ITALIC else FontStyle.FONT_SLANT_UPRIGHT, font.style.slant)
                // Android's own text in Roboto of this style is the oracle.
                val paint = paint().apply {
                    typeface = Typeface.create(Typeface.create("sans-serif", Typeface.NORMAL), if (bold) 700 else 400, italic)
                }
                val expected = Bitmap.createBitmap(80, 80, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.WHITE) }
                Canvas(expected).drawText("O", 20f, 40f, paint)
                val variant = listOf("normal", "italic", "bold", "bold-italic")[(if (bold) 2 else 0) + (if (italic) 1 else 0)]
                val layout = layout("Roboto", index.toString(), variant)
                val oracle = TextRunShaper.shapeTextRun("O", 0, 1, 0, 1, 0f, 0f, false, paint).getFont(0)
                // Android 12 uses RobotoStatic for sans-serif. Draw the requested variable family
                // from its file with explicit axes when the default is a different family.
                if (FontTables.of(oracle)!!.names()!!.families.none { it == "Roboto" }) {
                    val source = android.graphics.fonts.SystemFonts.getAvailableFonts().first {
                        it.file?.name == "Roboto-Regular.ttf"
                    }
                    paint.typeface = Typeface.Builder(source.file!!)
                        .setFontVariationSettings("'wght' ${if (bold) 700 else 400}, 'ital' ${if (italic) 1 else 0}, 'wdth' 100")
                        .build()!!
                    expected.eraseColor(Color.WHITE)
                    Canvas(expected).drawText("O", 20f, 40f, paint)
                }
                assertTrue(variant, expected.sameAs(render(layout, 20f, 40f, 80, 80)))
                pictures.add(render(layout, 20f, 40f, 80, 80))
                assertEquals("the same face again", face, library.faceNamed("Roboto", bold, italic))
            }
        }
        for (first in pictures.indices) {
            for (second in 0 until first) assertTrue("$first and $second", !pictures[first].sameAs(pictures[second]))
        }
    }

    @Test
    fun unsupportedNamesAndIndicesUseAltText() {
        val (regular, _) = serif()
        val name = FontTables.of(regular)!!.names()!!.postScript.first()
        val expected = MathLayout(math("<math><mtext>fallback</mtext></math>"), style())
        for (invalid in listOf("", "0", "-1", "1.5", "55296", "65535", "1114112")) {
            assertEquals(expected.width, layout(name, invalid).width, 0.01f)
        }
        for (invalid in listOf("No Such Font", "serif", "$name, serif", "a".repeat(257))) {
            val actual = layout(invalid, index.toString())
            assertEquals(expected.width, actual.width, 0.01f)
            assertTrue(render(expected, 10f, 40f, 200, 80).sameAs(render(actual, 10f, 40f, 200, 80)))
        }
    }
}
