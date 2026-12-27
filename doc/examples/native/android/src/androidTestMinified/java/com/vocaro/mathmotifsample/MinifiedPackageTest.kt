package com.vocaro.mathmotifsample

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** The package in an app that R8 has shrunk, optimized and renamed, with only the package's own rules for it. */
class MinifiedPackageTest {
    private val square = "<math><msup><mi>x</mi><mn>2</mn></msup></math>"

    /** Without this the other tests would say nothing. */
    @Test
    fun thePackageIsMinified() {
        assertThrows(ClassNotFoundException::class.java) { Class.forName("com.vocaro.mathmotif.MathLayout") }
    }

    @Test
    fun formulasAreParsedAndRead() {
        assertEquals("x au carré", PackageUser.readsMathML(square, "fr"))
        assertEquals("x squared", PackageUser.readsLatex("x^2"))
        assertEquals("é", PackageUser.readsAnEncoding("ISO-8859-1", "é"))
        assertEquals("unknown", PackageUser.refuses("<math><unknown/></math>"))
    }

    @Test
    fun formulasAreLaidOutAndDrawn() {
        // Of the math font, of a font that Android falls back to, of its color font, and of one that a glyph names.
        for (content in listOf("<mn>1</mn>", "<mtext>\u05D0</mtext>", "<mtext>\uD83D\uDE00</mtext>",
            "<mi><mglyph fontfamily=\"Roboto\" index=\"40\" alt=\"a\"/></mi>")) {
            assertTrue(content, PackageUser.draws("<math>$content</math>") > 50)
        }
    }

    @Test
    fun aVocabularyOfTheAppsComposes() {
        assertEquals("x by itself", PackageUser.readsWithItsOwnVocabulary(square, null))
        val failure = assertThrows(UnsupportedOperationException::class.java) { PackageUser.readsWithItsOwnVocabulary(square, "no words") }
        assertEquals("no words", failure.message)
    }
}
