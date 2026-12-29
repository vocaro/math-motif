package com.vocaro.mathmotif

import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

/** The words that a `piecewise` is drawn with, by the cases that the core and every binding run. */
class SharedLanguageTests {
    @Test
    fun sharedLanguages() {
        val lines = Support.asset("shared-languages.tsv").toString(Charsets.UTF_8).trimEnd().lines()
        assertEquals(28, lines.size)
        val style = MathStyle(20f, font = Support.font("Ahem.ttf"))
        for (line in lines) {
            val (id, locale, markup, expected) = line.split('\t')
            val drawn = MathLayout(Support.math(markup), if (locale == "-") style else style.copy(locale = Locale.forLanguageTag(locale)))
            val reference = MathLayout(Support.math(expected), style)
            assertEquals(id, reference.width, drawn.width, 0.01f)
            assertEquals(id, reference.ascent, drawn.ascent, 0.01f)
            assertEquals(id, reference.descent, drawn.descent, 0.01f)
        }
    }
}
