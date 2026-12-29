package com.vocaro.mathmotif

import com.vocaro.mathmotif.Support.math
import com.vocaro.mathmotif.Support.style
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertSame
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
    fun aBlankHasItsPlaceAndTheWordsOfTheApp() {
        fun blank(id: String) = "<mpadded id='$id' width='2em' height='1em' depth='0.25em'><mi/></mpadded>"
        val formula = math("<math><mn>3</mn><mo>+</mo>${blank("a")}<mo>=</mo>${blank("b")}</math>")
        assertEquals("3 plus blank equals blank", formula.accessibilityDescription)
        val words = mapOf("a" to "première \uD835\uDD38", "b" to "", "c" to "none")
        assertEquals("3 plus première \uD835\uDD38 equals blank", formula.accessibilityDescription(Locale.ENGLISH, blanks = words).text)
        val elements = MathLayout(formula, style()).rows.single().elements
        assertEquals(listOf("a", "b"), elements.map { it.id })
        for (element in elements) {
            assertEquals(40f, element.frame.width(), 0.01f)
            assertEquals(-20f, element.frame.top, 0.01f)
            assertEquals(5f, element.frame.bottom, 0.01f)
        }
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

    /** Every formula of the core's speech fixture, in every vocabulary, as the file says. */
    @Test
    fun theFixturesFormulasReadAsTheCoreReadsThem() {
        fun tree(value: JSONObject): MathMLNode {
            val attributes = value.optJSONObject("attributes")?.let { map -> map.keys().asSequence().associateWith(map::getString) } ?: emptyMap()
            val children = value.optJSONArray("children")?.let { list -> List(list.length()) { tree(list.getJSONObject(it)) } } ?: emptyList()
            return MathMLNode(value.getString("name"), attributes, children, value.optString("text"))
        }
        var count = 0
        for (line in String(Support.asset("speech.jsonl")).lineSequence().filter(String::isNotBlank)) {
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
        assertEquals(6 * 864, count)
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

    /** A vocabulary written before there were words past [MathWord.END_LONG_DIVISION] has none of them. */
    @Test
    fun aVocabularyNeedNotHaveTheFurtherWords() {
        val without = object : MathVocabulary by Named("tlh") {
            override val words = Named("tlh").words.filterKeys { it <= MathWord.END_LONG_DIVISION }
        }
        val acuteBefore = object : MathVocabulary by Named("vo") {
            override val accentsBefore = setOf(MathWord.ACCENT_ACUTE)
        }
        val catalog = MathVocabularyCatalog(listOf(without, acuteBefore))
        val formula = math("<math><mi>A</mi><mo>⊕</mo><mover accent='true'><mi>x</mi><mo>´</mo></mover><mover accent='true'><mi>x</mi><mo>`</mo></mover></math>")
        assertEquals(MathReading("A ⊕ with_above(x, ´; 0; false) with_above(x, `; 0; false)", "tlh"), formula.accessibilityDescription(Locale.forLanguageTag("tlh"), catalog))
        assertEquals(
            MathReading("A circled_plus accent(accent_acute, x; 0; true) accent(accent_grave, x; 0; false)", "vo"),
            formula.accessibilityDescription(Locale.forLanguageTag("vo"), catalog),
        )
        // The built-in ones have every word.
        for (locale in MathReading.supportedLocales) {
            val words = MathBuiltInVocabulary(locale).words
            assertEquals(MathWord.entries.size, words.size)
            assertTrue(locale, words.values.all(String::isNotEmpty))
        }
    }

    /** A vocabulary written before there were phrases past [MathPhrase.RESULT] says nothing for them. */
    @Test
    fun aVocabularyNeedNotHaveTheLastPhrases() {
        val without = object : MathVocabulary by Named("vo") {
            override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String =
                if (phrase > MathPhrase.RESULT) "" else Named("vo").compose(phrase, parts, number, flag)
        }
        val catalog = MathVocabularyCatalog(listOf(Named("tlh"), without))
        val formula = math("<math><mtable><mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mo>(</mo><mfrac linethickness='0'><mi>n</mi><mi>k</mi></mfrac><mo>)</mo></mtd></mlabeledtr><mtr><mtd><menclose notation='updiagonalstrike'><mi>x</mi></menclose></mtd><mtd><mfrac linethickness='0'><mi>n</mi><mi>k</mi></mfrac></mtd></mtr></mtable></math>")
        assertEquals(
            MathReading("equation_line(; 1; false) binomial(n, k; 0; true) , label(1; 0; false) equation_line(; 2; false) struck(x; 0; true) , above(n, k; 0; true)", "tlh"),
            formula.accessibilityDescription(Locale.forLanguageTag("tlh"), catalog),
        )
        assertEquals(
            MathReading("row(; 1; false) open_paren fraction(n, k; 0; true) close_paren , 1 row(; 2; false) x , fraction(n, k; 0; true)", "vo"),
            formula.accessibilityDescription(Locale.forLanguageTag("vo"), catalog),
        )
        val cases = math("<math><mrow><mo>{</mo><mtable columnalign='left'><mtr><mtd><menclose notation='box'><mi>x</mi></menclose></mtd><mtd><mi>y</mi></mtd></mtr></mtable></mrow><munderover><mrow><mi>x</mi><mi>y</mi></mrow><mi>k</mi><mi>n</mi></munderover><munder><mi>max</mi><mtable><mtr><mtd><mi>x</mi></mtd></mtr><mtr><mtd><mi>y</mi></mtd></mtr></mtable></munder></math>")
        assertEquals(
            MathReading("cases(case_line(; 1; false) boxed(x; 0; true) , y; 1; false) with_above(with_below(quantity(x y; 0; false), k; 0; false), n; 0; false) under(max, conditions(x , y; 0; false); 0; false)", "tlh"),
            cases.accessibilityDescription(Locale.forLanguageTag("tlh"), catalog),
        )
        assertEquals(
            MathReading("open_brace table(; 1; false) row(; 1; false) x , y over(under(x y, k; 0; false), n; 0; false) under(max, x , y; 0; false)", "vo"),
            cases.accessibilityDescription(Locale.forLanguageTag("vo"), catalog),
        )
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

    /** Composes as [Named] does, except where `work` says otherwise. */
    private fun vocabulary(work: (MathPhrase) -> Unit): MathVocabulary = object : MathVocabulary by Named("tlh") {
        override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String {
            work(phrase)
            return parts.joinToString(" ")
        }
    }

    private val klingon = Locale.forLanguageTag("tlh")

    @Test
    fun aVocabularyThatThrowsEndsTheReadingWithItsException() {
        val formula = math("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></math>")
        var isFailing = true
        var thrown: Exception? = null
        var calls = 0
        val catalog = MathVocabularyCatalog(listOf(vocabulary {
            if (isFailing) {
                calls++
                if (it == MathPhrase.SQUARED) throw IllegalStateException("no words").also { failure -> thrown = failure }
            }
        }))
        val failure = Support.refused<IllegalStateException> { formula.accessibilityDescription(klingon, catalog) }
        assertSame(thrown, failure)
        assertTrue(failure.stackTraceToString(), failure.stackTrace.any { it.className.startsWith(SpeechTests::class.java.name) && it.methodName == "compose" })
        // The first is the one, and nothing is composed after it.
        assertEquals(1, calls)
        // The catalog and the thread read as before.
        isFailing = false
        assertEquals("x plus y", formula.accessibilityDescription(klingon, catalog).text)
    }

    /** Runs `work` with this many frames of this function below it. */
    private fun <Result> under(frames: Int, work: () -> Result): Result = if (frames == 0) work() else under(frames - 1, work)

    /** What `work` returns or throws on a new thread with little stack, `frames` of it used before the call. */
    private fun <Result> onLittleStack(frames: Int, work: () -> Result): kotlin.Result<Result> {
        var result: kotlin.Result<Result>? = null
        val thread = Thread(null, { result = runCatching { under(frames, work) } }, "little stack", 128L shl 10)
        thread.start()
        thread.join(60_000)
        return checkNotNull(result) { "the reading did not return" }
    }

    /**
     * Where the reading thread has little stack left, the core goes on with a stack of its own, and the
     * package composes on another thread. How many frames that takes is ART's to say, so more are tried
     * until it is so: ART gives the thread 1 MB more than it is asked for, and a compiled frame of
     * `under` can be as small as 16 bytes, where an interpreted one is many times that.
     */
    @Test
    fun anExceptionReachesTheReaderFromAnotherThreadThanItsOwn() {
        val square = math("<math><msup><mi>x</mi><mn>2</mn></msup></math>")
        var composer: Thread? = null
        val failing = MathVocabularyCatalog(listOf(vocabulary {
            if (it == MathPhrase.SQUARED) {
                composer = Thread.currentThread()
                throw NoSuchElementException("no words")
            }
        }))
        val frames = (0..400_000 step 250).firstOrNull { frames ->
            var reader: Thread? = null
            val result = onLittleStack(frames) {
                reader = Thread.currentThread()
                square.accessibilityDescription(klingon, failing)
            }
            assertEquals("$frames frames", "java.util.NoSuchElementException: no words", result.exceptionOrNull().toString())
            composer !== reader
        }
        assertNotNull("every phrase was composed on the reading thread", frames)
        // The package's thread composes the next reading's phrases.
        val working = MathVocabularyCatalog(listOf(vocabulary { }))
        assertEquals(MathReading("x", "tlh"), onLittleStack(frames!!) { square.accessibilityDescription(klingon, working) }.getOrThrow())
    }

    @Test
    fun aVocabularyMayReadAnotherFormulaAndCatchItsException() {
        val inner = MathVocabularyCatalog(listOf(vocabulary { throw UnsupportedOperationException("inner") }))
        val square = math("<math><msup><mi>x</mi><mn>2</mn></msup></math>")
        var caught = 0
        val outer = MathVocabularyCatalog(listOf(vocabulary {
            if (it != MathPhrase.SQUARED) return@vocabulary
            Support.refused<UnsupportedOperationException> { square.accessibilityDescription(klingon, inner) }
            caught++
        }))
        assertEquals("x", square.accessibilityDescription(klingon, outer).text)
        assertEquals(1, caught)
    }

    @Test
    fun aDeepTreeOfAHostsIsReadAsFarAsTheBounds() {
        var deep = MathMLNode("mn", text = "7")
        repeat(5_000) { deep = MathMLNode("mrow", children = listOf(MathMLNode("mn", text = "1"), deep)) }
        val reading = deep.accessibilityDescription(Locale.ENGLISH)
        assertTrue(reading.text, reading.text.startsWith("1 1 1") && !reading.text.contains("7"))
        assertEquals(MathLimit.DEPTH, reading.exceededLimit)
        assertEquals(null, MathMLNode("mn", text = "7").accessibilityDescription(Locale.ENGLISH).exceededLimit)
        val long = MathMLNode("mtext", text = "a".repeat(50_001))
        assertEquals(MathReading("", "en", MathLimit.TEXT_LENGTH), long.accessibilityDescription(Locale.ENGLISH))
        // More than is handed over, in what is not read aloud: the tree alone knows of it.
        val hidden = MathMLNode("mphantom", children = List(100_000) { MathMLNode("mn", text = "7") })
        assertEquals(MathLimit.NODES, hidden.accessibilityDescription(Locale.ENGLISH).exceededLimit)
    }
}
