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
import java.io.File
import java.util.Locale
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import kotlin.math.ceil

/** Opt-in timings of the public package API, with the same workload as the Swift and Windows probes. */
class PackageProbe {
    private fun <T> firstCall(action: () -> T): Pair<T, Long> {
        val start = System.nanoTime()
        val result = action()
        return Pair(result, System.nanoTime() - start)
    }

    private fun memory(): JSONObject {
        val status = File("/proc/self/status").readLines()
        fun bytes(key: String) = status.first { it.startsWith("$key:") }.substringAfter(':').trim().substringBefore(' ').toLong() * 1024
        return JSONObject().put("residentBytes", bytes("VmRSS")).put("peakResidentBytes", bytes("VmHWM"))
    }

    private fun measure(formula: String, work: String, result: String, firstCall: Long, count: Int, rounds: Int, action: () -> Unit): JSONObject {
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
            .put("firstCallNanoseconds", firstCall)
            .put("cpuMilliseconds", cpu).put("wallMilliseconds", wall).put("callNanoseconds", calls)
    }

    private fun concurrentLayouts(nodes: List<MathMLNode>, style: MathStyle, count: Int): JSONArray {
        val widths = nodes.map { MathLayout(it, style).width }
        val total = count * nodes.size
        val result = JSONArray()
        for (workers in listOf(1, 4)) {
            val executor = Executors.newFixedThreadPool(workers)
            val start = System.nanoTime()
            try {
                executor.invokeAll((0 until workers).map { worker -> Callable {
                    for (index in worker until total step workers) {
                        val formula = index % nodes.size
                        check(MathLayout(nodes[formula], style).width == widths[formula])
                    }
                } }).forEach { it.get() }
            } finally {
                executor.shutdown()
            }
            result.put(JSONObject().put("workers", workers).put("calls", total).put("wallNanoseconds", System.nanoTime() - start))
        }
        return result
    }

    @Test
    fun measurePackage() {
        val arguments = InstrumentationRegistry.getArguments()
        assumeTrue(arguments.getString("performanceProbe") == "true")
        val count = arguments.getString("count")?.toInt() ?: 200
        val rounds = arguments.getString("rounds")?.toInt() ?: 5
        require(count > 0 && rounds > 0)
        val before = memory()
        val style = MathStyle(fontSize = 20f, font = Support.stix())
        val rows = JSONArray()
        val nodes = mutableListOf<MathMLNode>()
        val workload = arguments.getString("workload") ?: "formulas.tsv"
        for (line in Support.asset(workload).toString(Charsets.UTF_8).lineSequence().filter { it.isNotEmpty() }) {
            val (name, markup) = line.split('\t', limit = 2)
            val bytes = if (markup.startsWith("<?xml") && markup.contains("encoding=\"ISO-8859-1\""))
                markup.toByteArray(Charsets.ISO_8859_1) else markup.toByteArray()
            val (node, parseTime) = firstCall { MathMLNode.parse(bytes) }
            nodes.add(node)
            val (layout, layoutTime) = firstCall { MathLayout(node, style) }
            rows.put(measure(name, "parse", node.name, parseTime, count, rounds) { MathMLNode.parse(bytes) })
            val metrics = String.format(Locale.ROOT, "%.3f wide, %.3f above, %.3f below", layout.width, layout.ascent, layout.descent)
            rows.put(measure(name, "layout", metrics, layoutTime, count, rounds) { MathLayout(node, style) })
            val (reading, readingTime) = firstCall { node.accessibilityDescription }
            rows.put(measure(name, "reading", reading, readingTime, count, rounds) { node.accessibilityDescription })
            val width = ceil(layout.width).toInt() + 8
            val height = ceil(layout.ascent + layout.descent).toInt() + 8
            fun render() {
                val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
                bitmap.eraseColor(Color.WHITE)
                layout.draw(Canvas(bitmap), 4f, 4f + layout.ascent)
                bitmap.recycle()
            }
            val (_, renderTime) = firstCall(::render)
            rows.put(measure(name, "render", "${width}x${height}", renderTime, count, rounds, ::render))
        }
        val concurrent = concurrentLayouts(nodes, style, count)
        val report = JSONObject().put("platform", "Android").put("system", "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
            .put("simulator", JSONObject().put("model", Build.MODEL).put("abi", Build.SUPPORTED_ABIS.first()).put("fingerprint", Build.FINGERPRINT))
            .put("fontSize", 20).put("count", count).put("rounds", rounds).put("rows", rows)
            .put("memoryBefore", before).put("memoryAfter", memory()).put("concurrentLayouts", concurrent)
        InstrumentationRegistry.getInstrumentation().sendStatus(0, Bundle().apply { putString("PROBE_JSON", report.toString()) })
    }
}
