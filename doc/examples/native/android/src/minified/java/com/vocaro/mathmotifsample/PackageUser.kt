package com.vocaro.mathmotifsample

import android.graphics.Bitmap
import android.graphics.Canvas
import com.vocaro.mathmotif.MathBuiltInVocabulary
import com.vocaro.mathmotif.MathLayout
import com.vocaro.mathmotif.MathMLNode
import com.vocaro.mathmotif.MathPhrase
import com.vocaro.mathmotif.MathRegionalVocabulary
import com.vocaro.mathmotif.MathStyle
import com.vocaro.mathmotif.MathVocabularyCatalog
import java.nio.charset.Charset
import java.util.Locale

/**
 * What an app does with the package, in code that R8 minifies with it. Each function takes one way through
 * the package's native library and back. No type of the package is in a signature, so that keeping
 * these functions keeps nothing of it.
 */
object PackageUser {
    @JvmStatic
    fun readsMathML(markup: String, language: String): String =
        MathMLNode.parse(markup.toByteArray()).accessibilityDescription(Locale.forLanguageTag(language)).text

    @JvmStatic
    fun readsLatex(latex: String): String = MathMLNode.parseLatex(latex).accessibilityDescription

    /** The core asks Android to decode a legacy encoding. */
    @JvmStatic
    fun readsAnEncoding(name: String, text: String): String =
        MathMLNode.parse("<?xml version=\"1.0\" encoding=\"$name\"?><math><mtext>$text</mtext></math>".toByteArray(Charset.forName(name)))
            .children.first().text

    /** How many pixels a formula covers. The core asks Android for the fonts of characters that the math font lacks. */
    @JvmStatic
    fun draws(markup: String): Int {
        val layout = MathLayout(MathMLNode.parse(markup.toByteArray()), MathStyle(40f))
        val bitmap = Bitmap.createBitmap(200, 100, Bitmap.Config.ARGB_8888)
        layout.draw(Canvas(bitmap), 10f, 70f)
        val pixels = IntArray(200 * 100)
        bitmap.getPixels(pixels, 0, 200, 0, 0, 200, 100)
        return pixels.count { it != 0 }
    }

    /** What the package refuses a formula with: the element it does not know. */
    @JvmStatic
    fun refuses(markup: String): String = try {
        draws(markup)
        ""
    } catch (refusal: com.vocaro.mathmotif.MathLayoutException.Unsupported) {
        refusal.element
    }

    private class Regional(private val failure: String?) : MathRegionalVocabulary("en-AU", MathBuiltInVocabulary("en")) {
        override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String {
            if (phrase != MathPhrase.SQUARED) return super.compose(phrase, parts, number, flag)
            failure?.let { throw UnsupportedOperationException(it) }
            return parts[0] + " by itself"
        }
    }

    /** Reads with a vocabulary of the app's, which only the catalog refers to, after the garbage is collected. */
    @JvmStatic
    fun readsWithItsOwnVocabulary(markup: String, failure: String?): String {
        val catalog = MathVocabularyCatalog(listOf(Regional(failure)))
        repeat(5) {
            Runtime.getRuntime().gc()
            Thread.sleep(50)
        }
        return MathMLNode.parse(markup.toByteArray()).accessibilityDescription(Locale.forLanguageTag("en-AU"), catalog).text
    }
}
