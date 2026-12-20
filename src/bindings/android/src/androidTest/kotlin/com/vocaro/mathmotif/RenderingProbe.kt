package com.vocaro.mathmotif

import android.graphics.Bitmap
import androidx.test.platform.app.InstrumentationRegistry
import com.vocaro.mathmotif.Support.math
import com.vocaro.mathmotif.Support.render
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import kotlin.math.ceil

/**
 * Writes renderings as PNGs for a person to look at, when the run asks for them. Install the
 * debug instrumentation APK after Gradle's connected test run, which uninstalls it:
 *
 *     adb install -r src/bindings/android/build/outputs/apk/androidTest/debug/math-motif-debug-androidTest.apk
 *     adb shell am instrument -w -e renderings true -e class com.vocaro.mathmotif.RenderingProbe \
 *         com.vocaro.mathmotif.test/androidx.test.runner.AndroidJUnitRunner
 *     adb pull /sdcard/Android/data/com.vocaro.mathmotif.test/files/renderings
 *
 * With `-e font FILE`, in the test font of that name instead of the system's.
 */
class RenderingProbe {
    @Test
    fun renderings() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("renderings") == "true")
        val font = arguments.getString("font")?.let { Support.font(it) }
        val directory = File(InstrumentationRegistry.getInstrumentation().context.getExternalFilesDir(null), "renderings")
        directory.mkdirs()
        val formulas = InstrumentationRegistry.getInstrumentation().context.assets.open("rendering-probe.tsv")
            .bufferedReader().use { it.readLines() }
        for (line in formulas) {
            val (name, markup) = line.split('\t', limit = 2)
            val layout = MathLayout(math(markup), MathStyle(56f, font = font))
            val bitmap = render(layout, 24f, 24f + ceil(layout.ascent), ceil(layout.width).toInt() + 48, ceil(layout.ascent + layout.descent).toInt() + 48)
            File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
    }
}
