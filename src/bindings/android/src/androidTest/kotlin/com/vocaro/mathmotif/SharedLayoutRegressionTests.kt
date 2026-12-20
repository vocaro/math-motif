package com.vocaro.mathmotif

import android.graphics.Bitmap
import android.graphics.Color
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.ceil

class SharedLayoutRegressionTests {
    @Test
    fun sharedLayoutAndRendering() {
        val lines = Support.asset("shared-layout.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }.toList()
        assertEquals(24, lines.size)
        for (line in lines) {
            val fields = line.split('\t')
            assertEquals(7, fields.size)
            val (id, font, weight, width, first) = fields
            val markup = fields[5]
            val bitmap = Bitmap.createBitmap(8, 4, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLACK) }
            val icon = MathImage(bitmap, stretchDirection = MathImageStretchDirection.HORIZONTAL,
                italicCorrection = 2f, topAccentAttachment = 4f)
            val provider = MathImageProvider { source -> if (source == "shared-icon") icon else null }
            val style = MathStyle(20f, font = Support.font(font, if (weight == "-") null else "'wght' $weight"), imageProvider = provider)
            val layout = MathLayout(Support.math(markup), style, maximumWidth = width.toFloatOrNull() ?: Float.POSITIVE_INFINITY,
                firstRowMaximumWidth = first.toFloatOrNull())
            val expected = fields[6].split(';').map { segment -> segment.split(',').map(String::toFloat) }
            val actual = listOf(listOf(layout.width, layout.ascent, layout.descent, layout.axisHeight, layout.widestUnbreakableWidth)) +
                layout.rows.map { listOf(it.originX, it.originY, it.width, it.ascent, it.descent) }
            assertEquals(id, expected.size, actual.size)
            expected.zip(actual).forEach { (reference, measured) ->
                assertEquals(id, reference.size, measured.size)
                reference.zip(measured).forEach { (a, b) -> assertEquals(id, a, b, 0.01f) }
            }
            val x = 16f
            val y = 16f + layout.ascent
            val bitmapWidth = ceil(layout.width + 32).toInt()
            val bitmapHeight = ceil(layout.ascent + layout.descent + 32).toInt()
            val rendered = Support.render(layout, x, y, bitmapWidth, bitmapHeight)
            val ink = requireNotNull(Support.ink(rendered)) { "$id has no ink" }
            assertTrue(id, ink.left >= x - 2 && ink.right <= x + layout.width + 2)
            assertTrue(id, ink.top >= 14 && ink.bottom <= y + layout.descent + 2)
            assertTrue(id, rendered.sameAs(Support.render(layout, x, y, bitmapWidth, bitmapHeight)))
        }
        println("Shared layout fixture: ${lines.size} geometry and raster cases")
    }

    @Test
    fun sharedExternalCorpusIsBoundedAndRepeatable() {
        val font = Support.stix()
        var accepted = 0
        var rejected = 0
        for (dataset in listOf("openstax-precalculus", "sre-mathspeak")) {
            val manifest = JSONObject(Support.asset("$dataset/manifest.json").toString(Charsets.UTF_8))
            val cases = manifest.getJSONArray("cases")
            for (index in 0 until cases.length()) {
                val sample = cases.getJSONObject(index)
                val id = sample.getString("id")
                val expected = sample.optString("expectedInvalidMarkup", "")
                try {
                    val formula = Support.math(sample.getString("markup"))
                    val style = MathStyle(sample.getDouble("fontSize").toFloat(), font = font)
                    val a = MathLayout(formula, style)
                    val b = MathLayout(formula, style)
                    val bounds = listOf(a.width, a.ascent, a.descent)
                    assertTrue(id, bounds.all { it.isFinite() && it in 0f..50_000f })
                    assertEquals(id, bounds, listOf(b.width, b.ascent, b.descent))
                    assertEquals(id, "", expected)
                    accepted++
                } catch (failure: MathLayoutException.InvalidMarkup) {
                    assertEquals(id, expected, failure.reason)
                    rejected++
                }
            }
        }
        assertEquals(393, accepted)
        assertEquals(3, rejected)
        println("Shared external corpus: $accepted layouts, $rejected expected rejections")
    }

}
