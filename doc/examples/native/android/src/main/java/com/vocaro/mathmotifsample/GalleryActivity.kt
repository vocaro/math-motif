package com.vocaro.mathmotifsample

import android.app.Activity
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.fonts.Font
import android.os.Bundle
import android.util.SizeF
import android.util.TypedValue
import android.view.View
import android.view.WindowInsets
import android.widget.AdapterView
import android.widget.ArrayAdapter
import android.widget.CheckBox
import android.widget.LinearLayout
import android.widget.Spinner
import android.widget.TextView
import com.vocaro.mathmotif.MathImage
import com.vocaro.mathmotif.MathImageProvider
import com.vocaro.mathmotif.MathLayout
import com.vocaro.mathmotif.MathMLNode
import com.vocaro.mathmotif.MathStyle
import java.util.Locale

internal data class Formula(val title: String, val display: Boolean, val node: MathMLNode)

class GalleryActivity : Activity() {
    internal lateinit var formulas: List<Formula>
    internal lateinit var formulaView: FormulaView
    internal lateinit var selector: Spinner
    internal lateinit var fontToggle: CheckBox
    internal lateinit var languageSelector: Spinner

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        formulas = assets.open("formulas.tsv").bufferedReader().useLines { lines ->
            lines.map { line ->
                val (title, mode, markup) = line.split('\t', limit = 3)
                Formula(title, mode == "display", MathMLNode.parse(markup.toByteArray()))
            }.toList()
        }
        val panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            val padding = (16 * resources.displayMetrics.density).toInt()
            setOnApplyWindowInsetsListener { view, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                view.setPadding(padding + bars.left, padding + bars.top, padding + bars.right, padding + bars.bottom)
                insets
            }
            setBackgroundColor(Color.WHITE)
        }
        selector = Spinner(this).apply {
            adapter = ArrayAdapter(this@GalleryActivity, android.R.layout.simple_spinner_dropdown_item, formulas.map { it.title })
            contentDescription = "Choose a formula"
        }
        formulaView = FormulaView(this)
        val reading = TextView(this).apply { textSize = 18f }
        languageSelector = Spinner(this).apply {
            adapter = ArrayAdapter(this@GalleryActivity, android.R.layout.simple_spinner_dropdown_item, listOf("System language", "English (UK)", "French"))
            id = View.generateViewId()
            contentDescription = "Spoken description language"
        }
        fontToggle = CheckBox(this).apply {
            text = "Use supplied STIX Two Math font"
            isEnabled = formulaView.stix != null
            setOnCheckedChangeListener { _, enabled -> formulaView.chooseFont(enabled) }
        }
        fun update() {
            val locale = when (languageSelector.selectedItemPosition) {
                1 -> Locale.UK
                2 -> Locale.FRENCH
                else -> Locale.getDefault()
            }
            val formula = formulas[selector.selectedItemPosition]
            val spoken = formula.node.accessibilityDescription(locale)
            formulaView.show(formula, spoken.text)
            reading.text = "${spoken.language}: ${spoken.text}"
        }
        val listener = object : AdapterView.OnItemSelectedListener {
            override fun onItemSelected(parent: AdapterView<*>?, view: View?, position: Int, id: Long) = update()
            override fun onNothingSelected(parent: AdapterView<*>?) = Unit
        }
        panel.addView(selector)
        panel.addView(TextView(this).apply {
            text = "Spoken description language"
            labelFor = languageSelector.id
        })
        panel.addView(languageSelector)
        panel.addView(fontToggle)
        panel.addView(formulaView, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        panel.addView(reading)
        setContentView(panel)
        selector.onItemSelectedListener = listener
        languageSelector.onItemSelectedListener = listener
        update()
    }
}

internal class FormulaView(context: Context) : View(context) {
    private val size = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 28f, resources.displayMetrics)
    private val padding = 12f * resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textSize = size; color = Color.BLACK }
    val stix: Font? = when {
        context.assets.list("math-motif-font-stix")?.contains("STIXTwoMath-Regular.otf") == true ->
            Font.Builder(context.assets, "math-motif-font-stix/STIXTwoMath-Regular.otf").build()
        context.assets.list("")?.contains("STIXTwoMath.otf") == true ->
            Font.Builder(context.assets, "STIXTwoMath.otf").build()
        else -> null
    }
    private val image = Bitmap.createBitmap(24, 24, Bitmap.Config.ARGB_8888).also { bitmap ->
        val diamond = Path().apply { moveTo(12f, 1f); lineTo(23f, 12f); lineTo(12f, 23f); lineTo(1f, 12f); close() }
        Canvas(bitmap).drawPath(diamond, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.rgb(0, 102, 153) })
    }
    private val images = MathImageProvider { source ->
        if (source == "diamond") MathImage(image, SizeF(size, size)) else null
    }
    internal var formula: Formula? = null
        private set
    private var useFont = false
    internal var layout: MathLayout? = null
        private set
    internal var hardwareDrawn = false
        private set

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        isFocusable = true
    }

    fun show(formula: Formula, spoken: String) {
        this.formula = formula
        contentDescription = spoken
        rebuild(width)
    }

    fun chooseFont(enabled: Boolean) { useFont = enabled; rebuild(width) }

    private fun prefixWidth(): Float = if (formula?.display == false) paint.measureText("Let  ") else 0f

    private fun rebuild(width: Int) {
        if (width <= 0) return
        val current = formula ?: return
        val available = (width - 2 * padding - prefixWidth()).coerceAtLeast(1f)
        hardwareDrawn = false
        layout = MathLayout(current.node, MathStyle(size, isDisplay = current.display,
            font = if (useFont) stix else null, imageProvider = images), maximumWidth = available)
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) = rebuild(w)

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val math = layout ?: return
        val baseline = padding + maxOf(math.ascent, -paint.ascent())
        val prefix = prefixWidth()
        if (prefix > 0) canvas.drawText("Let  ", padding, baseline, paint)
        val x = if (formula?.display == true) maxOf(padding, (width - math.width) / 2) else padding + prefix
        math.draw(canvas, x, baseline)
        hardwareDrawn = canvas.isHardwareAccelerated
    }
}
