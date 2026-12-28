package com.vocaro.mathmotif

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * Each case of `shared-errors.tsv` is the exception of its class, so that an app can tell bad markup from
 * a font that cannot be used, a defect in the package and a build without a parser.
 */
class SharedErrorTests {
    private fun named(failure: MathLayoutException): Pair<String, String> = when (failure) {
        is MathLayoutException.Unsupported -> "unsupported" to failure.element
        is MathLayoutException.LimitExceeded -> "limit" to failure.limit.name.lowercase().replace('_', '-')
        is MathLayoutException.InvalidMarkup -> "invalid" to failure.reason
        is MathLayoutException.FontUnavailable -> "font" to "-"
        is MathLayoutException.Internal -> "internal" to "-"
        is MathLayoutException.ParserUnavailable -> "parser" to failure.format
    }

    /** The input with what the fixture repeats written out: `⟦3*ab⟧` is `ababab`. */
    private fun expanded(input: String): String =
        Regex("⟦(\\d+)\\*([^⟧]*)⟧").replace(input) { it.groupValues[2].repeat(it.groupValues[1].toInt()) }

    @Test
    fun sharedErrors() {
        val lines = Support.asset("shared-errors.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }.toList()
        assertEquals(24, lines.size)
        val classes = HashSet<String>()
        for (line in lines) {
            val fields = line.split('\t')
            assertEquals(line, 6, fields.size)
            val (id, source) = fields
            val input = expanded(fields[2])
            val failure = if (source == "status") {
                // What the core answers only for a defect, for a font that the package does not hand it and
                // for a parser that this build has: the package's reading of the status alone.
                Native.failure(fields[3].toInt(), input.takeIf { it != "-" }) as MathLayoutException
            } else {
                try {
                    val node = if (source == "latex") MathMLNode.parseLatex(input) else MathMLNode.parse(input.toByteArray())
                    assertEquals(id, "layout", source)
                    MathLayout(node, Support.style())
                    fail(id)
                    continue
                } catch (failure: MathLayoutException) {
                    failure
                }
            }
            assertEquals(id, fields[4] to fields[5], named(failure))
            classes += fields[4]
        }
        assertEquals(setOf("unsupported", "limit", "invalid", "font", "internal", "parser"), classes)
    }

    @Test
    fun whatIsNotTheMarkupsFaultSaysSo() {
        // A name that this package has no case for comes from a library of other sources.
        assertTrue(Native.failure(2, "patience") is MathLayoutException.Internal)
        assertTrue(Native.failure(2, null) is MathLayoutException.Internal)
        assertEquals("font unavailable", MathLayoutException.FontUnavailable().message)
        assertEquals("internal error", MathLayoutException.Internal().message)
        val missing = MathLayoutException.ParserUnavailable("LaTeX")
        assertEquals("LaTeX", missing.format)
        assertTrue(missing.message!!.contains("without the LaTeX parser"))
    }
}
