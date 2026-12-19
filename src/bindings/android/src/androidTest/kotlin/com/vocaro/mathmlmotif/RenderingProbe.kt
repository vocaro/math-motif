package com.vocaro.mathmlmotif

import android.graphics.Bitmap
import androidx.test.platform.app.InstrumentationRegistry
import com.vocaro.mathmlmotif.Support.math
import com.vocaro.mathmlmotif.Support.render
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import kotlin.math.ceil

/**
 * Writes renderings as PNGs for a person to look at, when the run asks for them:
 *
 *     adb shell am instrument -w -e renderings true -e class com.vocaro.mathmlmotif.RenderingProbe \
 *         com.vocaro.mathmlmotif.test/androidx.test.runner.AndroidJUnitRunner
 *     adb pull /sdcard/Android/data/com.vocaro.mathmlmotif.test/files/renderings
 *
 * With `-e font FILE`, in the test font of that name instead of the system's.
 */
class RenderingProbe {
    private val formulas = mapOf(
        "quadratic" to "<math display='block'><mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac></math>",
        "matrix" to "<math display='block'><mi>A</mi><mo>=</mo><mfenced open='[' close=']'><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></mfenced></math>",
        "arrow" to "<math display='block'><mi>A</mi><mover><mo>→</mo><mtext>reaction</mtext></mover><mi>B</mi></math>",
        "sum" to "<math display='block'><munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup><mo>+</mo><msubsup><mo>∫</mo><mn>0</mn><mi>∞</mi></msubsup><msup><mi>e</mi><mrow><mo>−</mo><mi>t</mi></mrow></msup><mi>d</mi><mi>t</mi></math>",
        "mixed" to "<math><mtext>数学 שלום 😀</mtext><mo>≠</mo><mi mathvariant='double-struck'>R</mi><mo>+</mo><mi mathvariant='fraktur'>g</mi></math>",
    )

    @Test
    fun renderings() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("renderings") == "true")
        val font = arguments.getString("font")?.let { Support.font(it) }
        val directory = File(InstrumentationRegistry.getInstrumentation().context.getExternalFilesDir(null), "renderings")
        directory.mkdirs()
        for ((name, markup) in formulas) {
            val layout = MathLayout(math(markup), MathStyle(56f, font = font))
            val bitmap = render(layout, 24f, 24f + ceil(layout.ascent), ceil(layout.width).toInt() + 48, ceil(layout.ascent + layout.descent).toInt() + 48)
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
    }
}
