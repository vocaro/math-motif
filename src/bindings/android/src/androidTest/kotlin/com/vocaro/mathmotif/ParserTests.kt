package com.vocaro.mathmotif

import com.vocaro.mathmotif.Support.math
import com.vocaro.mathmotif.Support.refused
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class ParserTests {
    @Test
    fun latexMatchesMathML() {
        val latex = MathMLNode.parseLatex("""\frac{a}{b^2}""")
        val mathml = math("<math><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>")
        assertEquals(mathml, latex)
        assertEquals(mathml.accessibilityDescription, latex.accessibilityDescription)
        refused<MathLayoutException.InvalidMarkup> { MathMLNode.parseLatex("""\frac{a}""") }
    }

    @Test
    fun encodingsAreDecodedByAndroid() {
        val latin = """<?xml version="1.0" encoding="ISO-8859-1"?><math><mtext>é×</mtext></math>""".toByteArray(Charsets.ISO_8859_1)
        assertEquals("é×", MathMLNode.parse(latin).children.single().text)
        val japanese = """<?xml version="1.0" encoding="Shift_JIS"?><math><mtext>数学</mtext></math>""".toByteArray(charset("Shift_JIS"))
        assertEquals("数学", MathMLNode.parse(japanese).children.single().text)
    }

    @Test
    fun anEncodingThatIsNotOneIsRefused() {
        // 0x81 is no character of Shift_JIS's on its own.
        val malformed = """<?xml version="1.0" encoding="Shift_JIS"?><math><mtext>""".toByteArray() + byteArrayOf(0x81.toByte()) + "</mtext></math>".toByteArray()
        assertEquals("encoding", refused<MathLayoutException.InvalidMarkup> { MathMLNode.parse(malformed) }.reason)
    }

    /** The bytes of a field of a shared case, where `%` and two hexadecimal digits are one byte. */
    private fun unescaped(field: String): ByteArray {
        val bytes = java.io.ByteArrayOutputStream()
        val escaped = field.toByteArray(Charsets.UTF_8)
        var index = 0
        while (index < escaped.size) {
            if (escaped[index] == '%'.code.toByte()) {
                bytes.write(String(escaped, index + 1, 2, Charsets.US_ASCII).toInt(16))
                index += 3
            } else {
                bytes.write(escaped[index].toInt())
                index++
            }
        }
        return bytes.toByteArray()
    }

    /**
     * A tree on one line, as `shared-parser.tsv` has it: a name, attributes by name, text, where a mark
     * stands as the text before it, and children.
     */
    private fun described(node: MathMLNode, parent: String = ""): String = buildString {
        append(node.name)
        if (node.attributes.isNotEmpty()) append(node.attributes.toSortedMap().entries.joinToString(" ", "[", "]") { "${it.key}=\"${it.value}\"" })
        if (node.text.isNotEmpty()) append("\"${node.text}\"")
        node.tokenTextOffset?.let { append("@\"${parent.substring(0, it)}\"") }
        if (node.children.isNotEmpty()) append(node.children.joinToString(" ", "(", ")") { described(it, node.text) })
    }

    /** The cases that every binding runs: the same tree, or the same refusal for the same reason. */
    @Test
    fun sharedDocuments() {
        val lines = Support.asset("shared-parser.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }.toList()
        assertEquals(59, lines.size)
        for (line in lines) {
            val fields = line.split('\t')
            assertEquals(line, 4, fields.size)
            val outcome = try {
                "tree" to described(MathMLNode.parse(unescaped(fields[2])))
            } catch (refusal: MathLayoutException.InvalidMarkup) {
                "invalid" to refusal.reason
            } catch (_: MathLayoutException.LimitExceeded) {
                "limit" to "-"
            }
            assertEquals(fields[0], fields[1] to unescaped(fields[3]).toString(Charsets.UTF_8), outcome)
        }
    }

    /** The cases that every binding runs: the core reads the declaration, so each gives the same answer. */
    @Test
    fun sharedEncodingDeclarations() {
        val lines = Support.asset("shared-encodings.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }.toList()
        assertEquals(27, lines.size)
        for (line in lines) {
            val fields = line.split('\t')
            assertEquals(line, 4, fields.size)
            val document = unescaped(fields[2])
            when (fields[1]) {
                "text" -> assertEquals(fields[0], fields[3], MathMLNode.parse(document).children.first().text)
                "encoding" -> assertEquals(fields[0], "encoding", refused<MathLayoutException.InvalidMarkup> { MathMLNode.parse(document) }.reason)
                else -> throw AssertionError("${fields[0]} has the outcome ${fields[1]}")
            }
        }
    }

    @Test
    fun treesOfAnyDepthCompare() {
        fun chain(): MathMLNode {
            var node = MathMLNode("mi", text = "x")
            repeat(200_000) { node = MathMLNode("mrow", children = listOf(node)) }
            return node
        }
        val first = chain()
        assertEquals(first, chain())
        assertEquals(first.hashCode(), chain().hashCode())
        assertNotEquals(first, MathMLNode("mrow", children = listOf(first)))
    }
}
