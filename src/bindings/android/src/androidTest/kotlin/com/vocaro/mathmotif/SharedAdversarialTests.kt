package com.vocaro.mathmotif

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SharedAdversarialTests {
    @Test
    fun sharedAdversarialMarkup() {
        val lines = Support.asset("shared-adversarial.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }.toList()
        assertEquals(81, lines.size)
        var layouts = 0
        var refusals = 0
        for (line in lines) {
            val fields = line.split('\t')
            assertEquals(7, fields.size)
            val (id, format, expected) = fields
            val markup = fields[3] + fields[4].repeat(fields[6].toInt()) + fields[5]
            val outcome = try {
                val node = if (format == "xml") Support.math(markup) else MathMLNode.parseLatex(markup)
                assertEquals(id, node.accessibilityDescription, node.accessibilityDescription)
                val layout = MathLayout(node, Support.style())
                assertTrue(id, listOf(layout.width, layout.ascent, layout.descent).all { it.isFinite() && it in 0f..50_000f })
                Support.render(layout, 8f, 24f, 64, 64)
                layouts++
                "layout"
            } catch (failure: MathLayoutException) {
                refusals++
                when (failure) {
                    is MathLayoutException.InvalidMarkup -> "invalid"
                    is MathLayoutException.LimitExceeded -> "limit"
                    is MathLayoutException.Unsupported -> "unsupported"
                    is MathLayoutException.FontUnavailable -> "font"
                    is MathLayoutException.Internal -> "internal"
                    is MathLayoutException.ParserUnavailable -> "parser"
                }
            }
            if (expected != "bounded") assertEquals(id, expected, outcome)
        }
        assertTrue(layouts >= 12)
        assertTrue(refusals >= 12)
        println("Shared adversarial fixture: $layouts layouts, $refusals typed refusals")
    }
}
