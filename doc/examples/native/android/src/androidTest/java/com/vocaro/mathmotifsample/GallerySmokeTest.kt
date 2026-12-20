package com.vocaro.mathmotifsample

import android.content.Intent
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test
import java.util.Locale

class GallerySmokeTest {
    @Test fun packagedGalleryDrawsOnHardwareAndExposesReadings() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val activity = instrumentation.startActivitySync(Intent(instrumentation.targetContext, GalleryActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as GalleryActivity
        try {
            if (InstrumentationRegistry.getArguments().getString("requireStixCompanion") == "true") {
                assertNotNull(activity.formulaView.stix)
                val assets = instrumentation.targetContext.assets
                for (name in listOf("STIXTwoMath-Regular.otf", "OFL.txt", "FONTLOG.txt")) {
                    assets.open("math-motif-font-stix/$name").use { assertTrue(it.read() >= 0) }
                }
            }
            val fontOptions = if (activity.formulaView.stix != null) listOf(false, true) else listOf(false)
            for (useFont in fontOptions) for (index in activity.formulas.indices) for (language in 1..2) {
                val expected = activity.formulas[index].node.accessibilityDescription(
                    if (language == 1) Locale.UK else Locale.FRENCH).text
                instrumentation.runOnMainSync {
                    activity.fontToggle.isChecked = useFont
                    activity.selector.setSelection(index)
                    activity.languageSelector.setSelection(language)
                }
                instrumentation.waitForIdleSync()
                val deadline = System.currentTimeMillis() + 5000
                do {
                    var ready = false
                    instrumentation.runOnMainSync {
                        val view = activity.formulaView
                        ready = view.formula == activity.formulas[index] && view.hardwareDrawn &&
                            view.layout?.width?.let { it > 0 } == true &&
                            view.contentDescription == expected
                    }
                    if (ready) break
                    Thread.sleep(25)
                    if (System.currentTimeMillis() >= deadline) fail("Formula $index did not draw with the selected language $language")
                } while (true)
            }
        } finally {
            instrumentation.runOnMainSync { activity.finish() }
        }
    }
}
