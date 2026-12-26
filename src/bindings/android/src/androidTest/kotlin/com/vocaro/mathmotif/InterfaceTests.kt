package com.vocaro.mathmotif

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class InterfaceTests {
    @Test
    fun theLoadedLibraryHasTheInterfaceOfThisPackage() {
        assertEquals(Native.INTERFACE_VERSION, Native.abiVersion())
        assertNull(Native.mismatch(Native.abiVersion()))
    }

    @Test
    fun aLibraryWithAnotherInterfaceIsRefusedByBothNumbers() {
        val other = Native.INTERFACE_VERSION + 41
        val message = Native.mismatch(other)!!
        assertTrue(message, message.contains("has version $other of its C interface"))
        assertTrue(message, message.contains("needs version ${Native.INTERFACE_VERSION}."))
    }

    @Test
    fun theLoadedLibraryHasTheWordsAndPhrasesOfThisPackage() {
        assertEquals(MathWord.entries.size, Native.wordCount())
        assertEquals(MathPhrase.entries.size, Native.phraseCount())
        assertNull(Native.countMismatch(Native.wordCount(), Native.phraseCount()))
    }

    @Test
    fun aLibraryWithAnotherNumberOfWordsOrPhrasesIsRefusedByBothNumbers() {
        val (words, phrases) = MathWord.entries.size to MathPhrase.entries.size
        for ((otherWords, otherPhrases) in listOf(words + 1 to phrases, words - 1 to phrases, words to phrases + 1)) {
            val message = Native.countMismatch(otherWords, otherPhrases)!!
            assertTrue(message, message.contains("has $otherWords words and $otherPhrases phrases"))
            assertTrue(message, message.contains("has $words words and $phrases phrases."))
        }
    }

    @Test
    fun everyFunctionOfTheLibraryIsRegisteredAsThisPackageDeclaresIt() {
        assertNull(Native.unregistered())
        val message = Native.undeclared("layout(J)[B")
        assertTrue(message, message.contains("has the method layout(J)[B, which this package does not declare with that signature"))
    }

    @Test
    fun aPhraseThatThisPackageDoesNotHaveIsRefused() {
        val vocabulary = MathBuiltInVocabulary("en")
        assertEquals("a b", Native.compose(vocabulary, MathPhrase.JOIN.ordinal, arrayOf("a", "b"), 0, false))
        for (number in listOf(-1, MathPhrase.entries.size)) {
            try {
                Native.compose(vocabulary, number, arrayOf("a"), 0, false)
            } catch (refusal: IllegalArgumentException) {
                assertTrue(refusal.message, refusal.message!!.contains("$number"))
                continue
            }
            throw AssertionError("phrase $number was composed")
        }
    }
}
