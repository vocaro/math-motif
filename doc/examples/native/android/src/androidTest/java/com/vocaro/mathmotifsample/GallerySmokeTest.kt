package com.vocaro.mathmotifsample

import android.content.Intent
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test

class GallerySmokeTest {
    @Test fun packagedGalleryDrawsOnHardwareAndExposesReadings() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val activity = instrumentation.startActivitySync(Intent(instrumentation.targetContext, GalleryActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as GalleryActivity
        try {
            val fontOptions = if (activity.formulaView.stix != null) listOf(false, true) else listOf(false)
            for (useFont in fontOptions) for (index in activity.formulas.indices) {
                instrumentation.runOnMainSync {
                    activity.fontToggle.isChecked = useFont
                    activity.selector.setSelection(index)
                }
                instrumentation.waitForIdleSync()
                val deadline = System.currentTimeMillis() + 5000
                do {
                    var ready = false
                    instrumentation.runOnMainSync {
                        val view = activity.formulaView
                        ready = view.formula == activity.formulas[index] && view.hardwareDrawn &&
                            view.layout?.width?.let { it > 0 } == true &&
                            view.contentDescription?.isNotBlank() == true
                    }
                    if (ready) break
                    Thread.sleep(25)
                    if (System.currentTimeMillis() >= deadline) fail("Formula $index did not draw with a reading")
                } while (true)
            }
        } finally {
            instrumentation.runOnMainSync { activity.finish() }
        }
    }
}
