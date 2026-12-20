package com.vocaro.mathcomparison

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.fonts.Font
import android.os.Build
import android.view.View
import androidx.test.platform.app.InstrumentationRegistry
import com.agog.mathdisplay.MTMathView
import com.agog.mathdisplay.MTFontManager
import com.agog.mathdisplay.parse.MTLineStyle
import com.agog.mathdisplay.parse.MTMathListBuilder
import com.agog.mathdisplay.parse.MTParseError
import com.agog.mathdisplay.parse.MTParseErrors
import com.agog.mathdisplay.render.MTTypesetter
import com.vocaro.mathmotif.MathLayout
import com.vocaro.mathmotif.MathMLNode
import com.vocaro.mathmotif.MathStyle
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Test
import java.io.File
import java.security.MessageDigest
import kotlin.math.ceil

private const val SIZE = 40f // Same device pixels, independent of the host's dp conversion.
private const val PADDING = 16
private data class Formula(val id: String, val display: Boolean, val latex: String)
private data class Geometry(val width: Float, val ascent: Float, val descent: Float) {
    fun json() = JSONObject().put("width", width).put("ascent", ascent).put("descent", descent)
}
private data class Drawing(val geometry: Geometry, val draw: (Canvas) -> Unit)

/** A minimal host view for the lower-level Motif API, with the same unconstrained measure as MTMathView. */
private class MotifView(context: Context, private val style: MathStyle) : View(context) {
    private var node: MathMLNode? = null
    private var formulaLayout: MathLayout? = null
    fun update(latex: String) {
        node = MathMLNode.parseLatex(latex)
        formulaLayout = null
        requestLayout()
        invalidate()
    }
    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val layout = formulaLayout ?: MathLayout(checkNotNull(node), style).also { formulaLayout = it }
        setMeasuredDimension(ceil(layout.width).toInt() + 2 * PADDING,
            ceil(layout.ascent + layout.descent).toInt() + 2 * PADDING)
    }
    override fun onDraw(canvas: Canvas) {
        val layout = checkNotNull(formulaLayout)
        layout.draw(canvas, PADDING.toFloat(), PADDING + layout.ascent)
    }
}

class ComparisonTest {
    private fun elapsed(action: () -> Unit): Long {
        val start = System.nanoTime()
        action()
        return System.nanoTime() - start
    }

    private fun samples(count: Int, before: () -> Unit = {}, action: () -> Unit): JSONArray {
        repeat(30) { before(); action() }
        return JSONArray().apply { repeat(count) { before(); put(elapsed(action)) } }
    }

    private fun measureView(view: View) {
        val spec = View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED)
        view.measure(spec, spec)
        view.layout(0, 0, view.measuredWidth, view.measuredHeight)
    }

    private fun bitmap(drawing: Drawing): Bitmap {
        val g = drawing.geometry
        require(g.width > 0 && g.ascent + g.descent > 0)
        return Bitmap.createBitmap(ceil(g.width).toInt() + 2 * PADDING,
            ceil(g.ascent + g.descent).toInt() + 2 * PADDING, Bitmap.Config.ARGB_8888)
    }

    private fun save(directory: File, name: String, target: Bitmap) {
        val pixels = IntArray(target.width * target.height)
        target.getPixels(pixels, 0, target.width, 0, 0, target.width, target.height)
        check(pixels.any { it != Color.WHITE }) { "Blank rendering: $name" }
        File(directory, "$name.png").outputStream().use { check(target.compress(Bitmap.CompressFormat.PNG, 100, it)) }
    }

    @Test fun compare() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val arguments = InstrumentationRegistry.getArguments()
        val app = instrumentation.targetContext
        val context = instrumentation.context
        val count = arguments.getString("calls")?.toInt() ?: 100
        val accepted = arguments.getString("acceptedCases").orEmpty().split(',').filter { it.isNotEmpty() }.toSet()
        val reverse = arguments.getString("reverse") == "true"
        require(count > 0)
        val physical = !Build.FINGERPRINT.contains("generic", ignoreCase = true) &&
            !Build.HARDWARE.contains("ranchu", ignoreCase = true) && !Build.HARDWARE.contains("goldfish", ignoreCase = true)
        require(accepted.isEmpty() || physical) { "Timing requires a physical Android device" }
        val formulas = context.assets.open("latex-comparison.tsv").bufferedReader().useLines { lines ->
            lines.drop(1).filter { it.isNotBlank() }.map {
                val (id, mode, latex) = it.split('\t', limit = 3)
                require(mode == "display" || mode == "inline")
                Formula(id, mode == "display", latex)
            }.toList()
        }
        require(accepted.all { id -> formulas.any { it.id == id } })
        val output = File(checkNotNull(app.getExternalFilesDir(null)), "comparison").apply { mkdirs() }
        val rows = JSONArray()
        val initialization = JSONObject()
        instrumentation.runOnMainSync {
            val fontBytes = app.assets.open("fonts/latinmodern-math.otf").use { it.readBytes() }
            val fontHash = MessageDigest.getInstance("SHA-256").digest(fontBytes).joinToString("") { "%02x".format(it) }
            check(fontHash == "6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f")
            lateinit var motifFont: Font
            lateinit var upstreamFont: com.agog.mathdisplay.render.MTFont
            fun initMotif() { initialization.put("motifFontNanoseconds", elapsed { motifFont = Font.Builder(app.assets, "fonts/latinmodern-math.otf").build() }) }
            fun initMath() { initialization.put("androidMathFontNanoseconds", elapsed { MTFontManager.setContext(app); upstreamFont = checkNotNull(MTFontManager.latinModernFontWithSize(SIZE)) }) }
            if (reverse) { initMath(); initMotif() } else { initMotif(); initMath() }
            for ((index, formula) in formulas.withIndex()) {
                val row = JSONObject().put("id", formula.id).put("mode", if (formula.display) "display" else "inline")
                fun <T> engine(name: String, parse: () -> T, layout: (T) -> Drawing,
                               makeView: () -> View, setFormula: (View) -> Unit) {
                    val engine = JSONObject()
                    row.put(name, engine)
                    try {
                        val created = System.nanoTime()
                        val view = makeView()
                        val viewCreation = System.nanoTime() - created
                        val first = elapsed { setFormula(view); measureView(view) }
                        val viewBitmap = Bitmap.createBitmap(view.measuredWidth, view.measuredHeight, Bitmap.Config.ARGB_8888)
                        val viewCanvas = Canvas(viewBitmap)
                        viewBitmap.eraseColor(Color.WHITE)
                        val firstDraw = elapsed { view.draw(viewCanvas) }
                        save(output, "${formula.id}-$name-view", viewBitmap)
                        val node = parse()
                        val prepared = layout(node)
                        val renderBitmap = bitmap(prepared)
                        val canvas = Canvas(renderBitmap)
                        renderBitmap.eraseColor(Color.WHITE)
                        prepared.draw(canvas)
                        save(output, "${formula.id}-$name", renderBitmap)
                        engine.put("geometry", prepared.geometry.json()).put("viewWidth", view.measuredWidth)
                            .put("viewHeight", view.measuredHeight).put("status", "rendered")
                        if (formula.id in accepted) {
                            engine.put("firstViewCreationNs", viewCreation).put("firstViewUpdateMeasureNs", first)
                                .put("firstViewDrawNs", firstDraw)
                                .put("parseNs", samples(count) { parse() })
                                .put("layoutNs", samples(count) { layout(node) })
                                .put("drawNs", samples(count, { renderBitmap.eraseColor(Color.WHITE) }) { prepared.draw(canvas) })
                                .put("endToEndNs", samples(count, { renderBitmap.eraseColor(Color.WHITE) }) { layout(parse()).draw(canvas) })
                                .put("viewUpdateMeasureNs", samples(count) { setFormula(view); measureView(view) })
                                .put("viewRedrawNs", samples(count, { viewBitmap.eraseColor(Color.WHITE) }) { view.draw(viewCanvas) })
                                .put("viewEndToEndNs", samples(count, { viewBitmap.eraseColor(Color.WHITE) }) {
                                    setFormula(view); measureView(view); view.draw(viewCanvas)
                                })
                        }
                        renderBitmap.recycle()
                        viewBitmap.recycle()
                    } catch (error: Exception) {
                        engine.put("status", "failed").put("error", "${error.javaClass.simpleName}: ${error.message}")
                    }
                }
                val motifStyle = MathStyle(SIZE, isDisplay = formula.display, font = motifFont)
                fun motif() = engine("motif", { MathMLNode.parseLatex(formula.latex) }, { node ->
                    val layout = MathLayout(node, motifStyle)
                    Drawing(Geometry(layout.width, layout.ascent, layout.descent)) { canvas ->
                        layout.draw(canvas, PADDING.toFloat(), PADDING + layout.ascent)
                    }
                }, { MotifView(app, motifStyle) }, { (it as MotifView).update(formula.latex) })
                fun androidMath() = engine("androidMath", {
                    val error = MTParseError()
                    val node = MTMathListBuilder.buildFromString(formula.latex, error)
                    check(error.errorcode == MTParseErrors.ErrorNone) { error.toString() }
                    checkNotNull(node)
                }, { node ->
                    val display = MTTypesetter.createLineForMathList(node, upstreamFont,
                        if (formula.display) MTLineStyle.KMTLineStyleDisplay else MTLineStyle.KMTLineStyleText)
                    Drawing(Geometry(display.width, display.ascent, display.descent)) { canvas ->
                        canvas.save()
                        canvas.translate(PADDING.toFloat(), PADDING + display.ascent)
                        canvas.scale(1f, -1f)
                        display.draw(canvas)
                        canvas.restore()
                    }
                }, {
                    MTMathView(app).apply {
                        font = upstreamFont
                        fontSize = SIZE
                        labelMode = if (formula.display) MTMathView.MTMathViewMode.KMTMathViewModeDisplay
                            else MTMathView.MTMathViewMode.KMTMathViewModeText
                        displayErrorInline = false
                        setPadding(PADDING, PADDING, PADDING, PADDING)
                    }
                }, {
                    (it as MTMathView).latex = formula.latex
                    check(it.lastError.errorcode == MTParseErrors.ErrorNone) { it.lastError.toString() }
                })
                if ((index % 2 == 0) != reverse) { motif(); androidMath() } else { androidMath(); motif() }
                rows.put(row)
            }
        }
        val report = JSONObject().put("model", Build.MODEL).put("manufacturer", Build.MANUFACTURER)
            .put("fingerprint", Build.FINGERPRINT).put("hardware", Build.HARDWARE)
            .put("api", Build.VERSION.SDK_INT).put("android", Build.VERSION.RELEASE)
            .put("densityDpi", app.resources.displayMetrics.densityDpi).put("abi", Build.SUPPORTED_ABIS.first())
            .put("fontSizePixels", SIZE).put("androidMathRevision", "170d8e373f3a345727ef1ada2ec34907de1fa1c8")
            .put("motifRevision", arguments.getString("motifRevision")).put("motifAarSha256", arguments.getString("motifAarSha256"))
            .put("fontInitialization", initialization).put("physicalDeviceLikely", physical)
            .put("acceptedCases", JSONArray(accepted.toList())).put("reverse", reverse).put("calls", count).put("rows", rows)
        File(output, "comparison.json").writeText(report.toString(2))
        val results = (0 until rows.length()).map { rows.getJSONObject(it) }
        fun rendered(row: JSONObject) = row.getJSONObject("motif").getString("status") == "rendered" &&
            row.getJSONObject("androidMath").getString("status") == "rendered"
        check(results.any(::rendered)) { "No case rendered through both engines; see comparison.json" }
        check(results.filter { it.getString("id") in accepted }.all(::rendered)) {
            "Accepted case failed; see comparison.json"
        }
    }
}
