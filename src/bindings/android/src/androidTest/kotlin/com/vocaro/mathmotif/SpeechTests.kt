package com.vocaro.mathmotif

import com.vocaro.mathmotif.Support.math
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

class SpeechTests {
    @Test
    fun aFormulaIsReadInEnglish() {
        assertEquals("x squared plus 1", math("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></math>").accessibilityDescription)
        assertEquals("1 plus 2 over 3", math("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>").accessibilityDescription)
    }

    @Test
    fun aLocaleSelectsItsVocabulary() {
        val formula = math("<math><mo>(</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn><mo>)</mo></math>")
        assertEquals(MathReading("parenthèse ouvrante x au carré plus 1 parenthèse fermante", "fr"), formula.accessibilityDescription(Locale.FRANCE))
        assertEquals("de", formula.accessibilityDescription(Locale.GERMAN).language)
        assertEquals(MathReading("open round bracket x squared plus 1 close round bracket", "en-GB"), formula.accessibilityDescription(Locale.UK))
        assertEquals(MathReading("open paren x squared plus 1 close paren", "en"), formula.accessibilityDescription(Locale.JAPAN))
        assertEquals("en", formula.accessibilityDescription(Locale.ROOT).language)
    }

    @Test
    fun theBuiltInLanguagesAreListed() {
        assertEquals(listOf("en", "fr", "de", "es", "it"), MathReading.languages)
        assertEquals(setOf("en", "fr", "de", "es", "it", "en-GB"), MathReading.supportedLocales.toSet())
    }

    @Test
    fun publishedVocabularyMetadataCannotBeMutated() {
        Support.refused<UnsupportedOperationException> { (MathReading.languages as MutableList<String>)[0] = "xx" }
        Support.refused<UnsupportedOperationException> { (MathReading.supportedLocales as MutableList<String>)[0] = "xx" }
        val builtIn = MathBuiltInVocabulary("en")
        val overrides = mutableMapOf(MathWord.PLUS to "regional plus")
        val region = MathRegionalVocabulary("en-AU", builtIn, overrides)
        overrides[MathWord.PLUS] = "changed"
        for (vocabulary in listOf(builtIn, region)) {
            Support.refused<UnsupportedOperationException> { (vocabulary.words as MutableMap<MathWord, String>).clear() }
            Support.refused<UnsupportedOperationException> { (vocabulary.accentsBefore as MutableSet<MathWord>).clear() }
            Support.refused<UnsupportedOperationException> { (vocabulary.ordinalRoots as MutableMap<String, String>).clear() }
        }
        val catalog = MathVocabularyCatalog(listOf(region))
        Support.refused<UnsupportedOperationException> { (catalog.languages as MutableList<String>).clear() }
        assertEquals("en-AU", catalog.languages.first())
        assertEquals("regional plus", region.words[MathWord.PLUS])
        assertEquals("x regional plus 1", math("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>")
            .accessibilityDescription(Locale.forLanguageTag("en-AU"), catalog).text)
    }

    /** Every formula of the core's speech fixture, in every vocabulary: what the Swift engine read. */
    @Test
    fun theFixturesFormulasReadAsTheCoreReadsThem() {
        fun tree(value: JSONObject): MathMLNode {
            val attributes = value.optJSONObject("attributes")?.let { map -> map.keys().asSequence().associateWith(map::getString) } ?: emptyMap()
            val children = value.optJSONArray("children")?.let { list -> List(list.length()) { tree(list.getJSONObject(it)) } } ?: emptyList()
            return MathMLNode(value.getString("name"), attributes, children, value.optString("text"))
        }
        var count = 0
        for (line in String(Support.asset("swift-speech.jsonl")).lineSequence().filter(String::isNotBlank)) {
            val case = JSONObject(line)
            val node = tree(case.getJSONObject("tree"))
            val readings = case.getJSONObject("readings")
            for (language in readings.keys()) {
                val reading = node.accessibilityDescription(Locale.forLanguageTag(language))
                assertEquals(line, readings.getString(language), reading.text)
                assertEquals(line, language, reading.language)
                count++
            }
        }
        assertEquals(6 * 730, count)
    }

    /** A vocabulary whose words are their names, and whose phrases show what they were given. */
    private class Named(override val language: String, private val missing: MathWord? = null, fourth: String = "fourth") : MathVocabulary {
        override val words = MathWord.entries.filter { it != missing }.associateWith { it.name.lowercase() }
        override val accentsBefore = setOf(MathWord.ACCENT_VECTOR)
        override val ordinalRoots = mapOf("4" to fourth)

        override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String = when (phrase) {
            MathPhrase.JOIN -> parts.filter(String::isNotEmpty).joinToString(" ")
            else -> "${phrase.name.lowercase()}(${parts.joinToString(", ")}; $number; $flag)"
        }
    }

    @Test
    fun aHostsVocabularyReadsInItsOwnWords() {
        val catalog = MathVocabularyCatalog(listOf(Named("tlh"), Named("vo", missing = MathWord.PLUS), Named("eo", fourth = "")))
        // The one with a word missing is left out, and so is the one with an empty ordinal.
        assertEquals(listOf("tlh") + MathReading.supportedLocales, catalog.languages)
        val formula = math("<math><msup><mi>𝔸</mi><mn>2</mn></msup><mo>+</mo><mroot><mi>é</mi><mn>4</mn></mroot><mo>+</mo><mover><mi>v</mi><mo>→</mo></mover></math>")
        val reading = formula.accessibilityDescription(Locale.forLanguageTag("tlh"), catalog)
        assertEquals("tlh", reading.language)
        assertEquals(
            "squared(𝔸; 0; false) plus ordinal_root(é, fourth; 0; false) plus accent(accent_vector, v; 0; true)",
            reading.text,
        )
        // Other locales read as they do without it.
        assertEquals("fr", formula.accessibilityDescription(Locale.FRENCH, catalog).language)
        assertEquals("en", formula.accessibilityDescription(Locale.forLanguageTag("vo"), catalog).language)
    }

    @Test
    fun regionalVocabularyInheritsWordsAndPhrases() {
        val region = object : MathRegionalVocabulary("en-AU", MathBuiltInVocabulary("en-GB"), mapOf(MathWord.PLUS to "regional plus")) {
            override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String =
                if (phrase == MathPhrase.SQUARED) "regional square " + parts[0] else super.compose(phrase, parts, number, flag)
        }
        val custom = MathRegionalVocabulary("tlh-AU", Named("tlh"), mapOf(MathWord.PLUS to "custom"))
        val inherited = MathRegionalVocabulary("en-NZ", region)
        val catalog = MathVocabularyCatalog(listOf(region, custom, inherited))
        val formula = math("<math><mo>(</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mtext>plus</mtext><mo>)</mo></math>")
        val expected = "open round bracket regional square x regional plus plus close round bracket"
        assertEquals(MathReading(expected, "en-AU"), formula.accessibilityDescription(Locale.forLanguageTag("en-AU"), catalog))
        assertEquals(MathReading(expected, "en-NZ"), formula.accessibilityDescription(Locale.forLanguageTag("en-NZ"), catalog))
        assertEquals("en", formula.accessibilityDescription(Locale.forLanguageTag("en-CA"), catalog).language)
        val root = math("<math><mroot><mi>x</mi><mn>4</mn></mroot></math>")
        assertEquals(root.accessibilityDescription(Locale.UK).text, root.accessibilityDescription(Locale.forLanguageTag("en-AU"), catalog).text)
        assertEquals("ordinal_root(x, fourth; 0; false)", root.accessibilityDescription(Locale.forLanguageTag("tlh-AU"), catalog).text)
        val results = java.util.concurrent.ConcurrentLinkedQueue<String>()
        val threads = List(4) { Thread { repeat(20) { results.add(formula.accessibilityDescription(Locale.forLanguageTag("en-AU"), catalog).text) } } }
        threads.forEach { it.start() }
        threads.forEach { it.join() }
        assertEquals(80, results.size)
        assertTrue(results.all { it == expected })
    }

    @Test
    fun aVocabularyThatThrowsLeavesItsPhraseOut() {
        val failing = object : MathVocabulary by Named("tlh") {
            override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String =
                if (phrase == MathPhrase.SQUARED) throw IllegalStateException("no") else parts.joinToString(" ")
        }
        val reading = math("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></math>")
            .accessibilityDescription(Locale.forLanguageTag("tlh"), MathVocabularyCatalog(listOf(failing)))
        assertEquals("tlh", reading.language)
        assertTrue(reading.text, reading.text.endsWith("plus 1"))
    }

    @Test
    fun aDeepTreeOfAHostsIsReadAsFarAsTheBounds() {
        var deep = MathMLNode("mn", text = "7")
        repeat(5_000) { deep = MathMLNode("mrow", children = listOf(MathMLNode("mn", text = "1"), deep)) }
        val reading = deep.accessibilityDescription
        assertTrue(reading, reading.startsWith("1 1 1") && !reading.contains("7"))
    }
}
