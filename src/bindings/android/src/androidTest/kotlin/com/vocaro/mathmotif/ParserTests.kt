package com.vocaro.mathmotif

import com.vocaro.mathmotif.Support.math
import com.vocaro.mathmotif.Support.refused
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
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
    fun aDocumentBecomesATree() {
        val root = math("""<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>""")
        assertEquals("math", root.name)
        assertEquals(mapOf("display" to "block"), root.attributes)
        val fraction = root.children.single()
        assertEquals("mfrac", fraction.name)
        assertEquals(listOf("mi", "msup"), fraction.children.map { it.name })
        assertEquals("a", fraction.children[0].text)
        assertEquals("2", fraction.children[1].children[1].text)
        assertNull(fraction.tokenTextOffset)
    }

    @Test
    fun aPrefixedDocumentReadsTheSame() {
        val plain = math("""<math><mi mathvariant="bold">x</mi></math>""")
        val prefixed = math("""<m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:mi mathvariant="bold">x</m:mi></m:math>""")
        assertEquals(plain, prefixed)
        assertEquals(plain.hashCode(), prefixed.hashCode())
        assertNotEquals(plain, math("<math><mi>x</mi></math>"))
    }

    @Test
    fun attributesOfOtherNamespacesAreIgnored() {
        val tokens = math("""<math xmlns:d="urn:x"><mi d:mathcolor="red" mathcolor="blue" d:mathsize="40px" xml:id="i">x</mi><mi mathcolor="blue" d:mathcolor="red">y</mi></math>""").children
        assertEquals(listOf(mapOf("mathcolor" to "blue", "id" to "i"), mapOf("mathcolor" to "blue")), tokens.map { it.attributes })
    }

    @Test
    fun anImageMarksItsPlaceInItsToken() {
        val token = math("""<math><mi>a<mglyph src="s" alt="t"/>b</mi></math>""").children.single()
        assertEquals("a\uFFFCb", token.text)
        assertEquals("mglyph", token.children.single().name)
        assertEquals(mapOf("src" to "s", "alt" to "t"), token.children.single().attributes)
    }

    /** The core counts in bytes of UTF-8: 𝟏 is four of them and two units of UTF-16. */
    @Test
    fun anAlignmentMarkIsPlacedInUnitsOfUTF16() {
        val token = math("<math><mtable><mtr><mtd><mn>𝟏é<malignmark/>2</mn></mtd></mtr></mtable></math>")
            .children.single().children.single().children.single().children.single()
        assertEquals("𝟏é2", token.text)
        assertEquals(3, token.children.single().tokenTextOffset)
    }

    @Test
    fun textPastTheBasicPlaneCrossesWhole() {
        val text = "𝑥 ≠ 😀 שלום"
        assertEquals(text, math("<math><mtext>$text</mtext></math>").children.single().text)
    }

    @Test
    fun whatIsNotXMLIsRefused() {
        refused<MathLayoutException.InvalidMarkup> { math("<math><mi>x</math>") }
        refused<MathLayoutException.InvalidMarkup> { MathMLNode.parse(ByteArray(0)) }
    }

    @Test
    fun aDocumentTypeIsRefused() {
        refused<MathLayoutException.InvalidMarkup> { math("""<!DOCTYPE math [<!ENTITY e "x">]><math><mi>&e;</mi></math>""") }
    }

    @Test
    fun lexicalXmlRulesAndTokenFlattening() {
        val token = math("<math><!-- <!DOCTYPE fake> --><mtext>a<![CDATA[<!DOCTYPE fake>]]><span><b>y</b></span>&amp;z</mtext></math>").children.single()
        assertEquals("a<!DOCTYPE fake>y&z", token.text)
        assertEquals(listOf("span"), token.children.map { it.name })
        for (invalid in listOf(
            "<math/><math/>", "<math/>trailing", "<math><mi>&alpha;</mi></math>",
            "<math><mi>&#0;</mi></math>", "<math><mi>&#x110000;</mi></math>",
            "<math><m:mi>x</m:mi></math>", "<math><mi a='1' a='2'>x</mi></math>",
            "<math><mi>\u0001</mi></math>", "<!DOCTYPE math SYSTEM 'file:///ignored'><math/>",
        )) {
            try {
                math(invalid)
                throw AssertionError("accepted invalid XML: $invalid")
            } catch (_: MathLayoutException.InvalidMarkup) {
                // Expected.
            }
        }
    }

    @Test
    fun deepMarkupIsRefused() {
        val deep = "<math>" + "<mrow>".repeat(100) + "<mi>x</mi>" + "</mrow>".repeat(100) + "</math>"
        refused<MathLayoutException.LimitExceeded> { math(deep) }
    }

    @Test
    fun encodingsAreDecodedByAndroid() {
        val latin = """<?xml version="1.0" encoding="ISO-8859-1"?><math><mtext>é×</mtext></math>""".toByteArray(Charsets.ISO_8859_1)
        assertEquals("é×", MathMLNode.parse(latin).children.single().text)
        val japanese = """<?xml version="1.0" encoding="Shift_JIS"?><math><mtext>数学</mtext></math>""".toByteArray(charset("Shift_JIS"))
        assertEquals("数学", MathMLNode.parse(japanese).children.single().text)
        val wide = "<math><mtext>数𝑥</mtext></math>".toByteArray(Charsets.UTF_16)
        assertEquals("数𝑥", MathMLNode.parse(wide).children.single().text)
    }

    @Test
    fun anEncodingThatIsNotOneIsRefused() {
        val unknown = refused<MathLayoutException.InvalidMarkup> { math("""<?xml version="1.0" encoding="no-such-encoding"?><math/>""") }
        assertEquals("encoding", unknown.reason)
        // 0x81 is no character of Shift_JIS's on its own.
        val malformed = """<?xml version="1.0" encoding="Shift_JIS"?><math><mtext>""".toByteArray() + byteArrayOf(0x81.toByte()) + "</mtext></math>".toByteArray()
        assertEquals("encoding", refused<MathLayoutException.InvalidMarkup> { MathMLNode.parse(malformed) }.reason)
    }

    /** The cases that every binding runs: the core reads the declaration, so each gives the same answer. */
    @Test
    fun sharedEncodingDeclarations() {
        val lines = Support.asset("shared-encodings.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }.toList()
        assertEquals(27, lines.size)
        for (line in lines) {
            val fields = line.split('\t')
            assertEquals(line, 4, fields.size)
            // `%` and two hexadecimal digits are one byte.
            val document = java.io.ByteArrayOutputStream()
            val escaped = fields[2].toByteArray(Charsets.UTF_8)
            var index = 0
            while (index < escaped.size) {
                if (escaped[index] == '%'.code.toByte()) {
                    document.write(String(escaped, index + 1, 2, Charsets.US_ASCII).toInt(16))
                    index += 3
                } else {
                    document.write(escaped[index].toInt())
                    index++
                }
            }
            when (fields[1]) {
                "text" -> assertEquals(fields[0], fields[3], MathMLNode.parse(document.toByteArray()).children.first().text)
                "encoding" -> assertEquals(fields[0], "encoding", refused<MathLayoutException.InvalidMarkup> { MathMLNode.parse(document.toByteArray()) }.reason)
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
