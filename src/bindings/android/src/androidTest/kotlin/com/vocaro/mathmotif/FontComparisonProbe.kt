package com.vocaro.mathmotif

import android.graphics.Bitmap
import androidx.test.platform.app.InstrumentationRegistry
import com.vocaro.mathmotif.Support.render
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import kotlin.math.ceil

/** Writes the typography guide's three formulas at 2× point sizes for a selected math font. */
class FontComparisonProbe {
    @Test
    fun renderings() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("fontComparison") == "true")
        val font = arguments.getString("font")?.let { Support.font(it) }
        val directory = File(InstrumentationRegistry.getInstrumentation().context.getExternalFilesDir(null), "font-comparison")
        directory.mkdirs()
        val samples = mapOf(
            "quadratic" to "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}",
            "nested" to "\\frac{a_i^2 + \\frac{b_j}{c_k}}{\\sqrt{1+x^2}}",
            "large-operator" to "\\sum_{i=1}^{n} \\frac{x_i^2}{1+x_i^2}",
        )
        for ((name, expression) in samples) {
            val node = MathMLNode.parseLatex(expression)
            val style = MathStyle(if (name == "nested") 36f else 56f, isDisplay = true, font = font)
            val layout = MathLayout(node, style)
            println("$name: width ${layout.width}, ascent ${layout.ascent}, descent ${layout.descent}")
            val bitmap = render(layout, 24f, 24f + ceil(layout.ascent), ceil(layout.width).toInt() + 48, ceil(layout.ascent + layout.descent).toInt() + 48)
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
    }
}
