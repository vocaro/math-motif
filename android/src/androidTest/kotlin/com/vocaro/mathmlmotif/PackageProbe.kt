package com.vocaro.mathmlmotif

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Debug
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.util.Locale
import kotlin.math.ceil

/** Opt-in timings of the public package API, with the same workload as the Swift and Windows probes. */
class PackageProbe {
    private fun measure(formula: String, work: String, result: String, count: Int, rounds: Int, action: () -> Unit): JSONObject {
        repeat(maxOf(count / 5, 1)) { action() }
        val cpu = JSONArray()
        val wall = JSONArray()
        repeat(rounds) {
            val startWall = System.nanoTime()
            val startCpu = Debug.threadCpuTimeNanos()
            repeat(count) { action() }
            cpu.put((Debug.threadCpuTimeNanos() - startCpu) / 1e6)
            wall.put((System.nanoTime() - startWall) / 1e6)
        }
        val calls = JSONArray()
        repeat(minOf(count, 1_000)) {
            val start = System.nanoTime()
            action()
            calls.put(System.nanoTime() - start)
        }
        return JSONObject().put("thread", "instrumentation thread").put("stackBytes", 0)
            .put("formula", formula).put("work", work).put("result", result)
            .put("cpuMilliseconds", cpu).put("wallMilliseconds", wall).put("callNanoseconds", calls)
    }

    @Test
    fun measurePackage() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("performanceProbe") == "true")
        val count = arguments.getString("count")?.toInt() ?: 200
        val rounds = arguments.getString("rounds")?.toInt() ?: 5
        require(count > 0 && rounds > 0)
        val style = MathStyle(fontSize = 20f, font = Support.stix())
        val rows = JSONArray()
        for (line in Support.asset("formulas.tsv").toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }) {
            val (name, markup) = line.split('\t', limit = 2)
            val bytes = markup.toByteArray()
            val node = MathMLNode.parse(bytes)
            val layout = MathLayout(node, style)
            rows.put(measure(name, "parse", node.name, count, rounds) { MathMLNode.parse(bytes) })
            val metrics = String.format(Locale.ROOT, "%.3f wide, %.3f above, %.3f below", layout.width, layout.ascent, layout.descent)
            rows.put(measure(name, "layout", metrics, count, rounds) { MathLayout(node, style) })
            rows.put(measure(name, "reading", node.accessibilityDescription, count, rounds) { node.accessibilityDescription })
            val width = ceil(layout.width).toInt() + 8
            val height = ceil(layout.ascent + layout.descent).toInt() + 8
            rows.put(measure(name, "render", "${width}x${height}", count, rounds) {
                val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
                bitmap.eraseColor(Color.WHITE)
                layout.draw(Canvas(bitmap), 4f, 4f + layout.ascent)
                bitmap.recycle()
            })
        }
        val report = JSONObject().put("platform", "Android").put("system", "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
            .put("simulator", JSONObject().put("model", Build.MODEL).put("abi", Build.SUPPORTED_ABIS.first()).put("fingerprint", Build.FINGERPRINT))
            .put("fontSize", 20).put("count", count).put("rounds", rounds).put("rows", rows)
        InstrumentationRegistry.getInstrumentation().sendStatus(0, Bundle().apply { putString("PROBE_JSON", report.toString()) })
    }
}
