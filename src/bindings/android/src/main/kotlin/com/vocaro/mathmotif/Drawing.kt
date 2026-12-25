package com.vocaro.mathmotif

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.fonts.Font
import java.nio.ByteBuffer
import java.util.Collections

/**
 * Turns a layout's commands into what the package draws. `input` is at the rows of a layout as
 * `put_layout` in the JNI layer writes one. The core's y grows upward from a row's baseline and a
 * canvas's downward, so every y changes its sign here, once.
 */
internal class Drawing(private val input: ByteBuffer, private val fonts: Fonts, private val images: Map<String, MathImage>) {
    /** One thing to draw, from the left end of its row's baseline. It never changes, so any thread may draw it. */
    sealed class Item {
        abstract fun draw(canvas: Canvas)
    }

    /**
     * Glyphs of one font at the paint's size, an x and a y for each.
     *
     * @property mirror Where the right edge of a run that is drawn mirrored goes: its positions are
     * then from its own left edge.
     * @property matrix What each glyph is changed by about its own origin, for the few runs that are.
     */
    private class Glyphs(
        val font: Font, val glyphs: IntArray, val positions: FloatArray, val paint: Paint,
        val mirror: FloatArray?, val matrix: Matrix?,
    ) : Item() {
        override fun draw(canvas: Canvas) {
            if (mirror == null && matrix == null) {
                canvas.drawGlyphs(glyphs, 0, positions, 0, glyphs.size, font, paint)
                return
            }
            val saved = canvas.save()
            if (mirror != null) {
                canvas.translate(mirror[0], mirror[1])
                canvas.scale(-1f, 1f)
            }
            if (matrix == null) {
                canvas.drawGlyphs(glyphs, 0, positions, 0, glyphs.size, font, paint)
            } else {
                for (index in glyphs.indices) {
                    canvas.save()
                    canvas.translate(positions[2 * index], positions[2 * index + 1])
                    canvas.concat(matrix)
                    canvas.drawGlyphs(glyphs, index, ORIGIN, 0, 1, font, paint)
                    canvas.restore()
                }
            }
            canvas.restoreToCount(saved)
        }
    }

    private class Fill(val rect: RectF, val paint: Paint) : Item() {
        override fun draw(canvas: Canvas) = canvas.drawRect(rect, paint)
    }

    /** Filled or stroked, as its paint says. */
    private class Shape(val path: Path, val paint: Paint) : Item() {
        override fun draw(canvas: Canvas) = canvas.drawPath(path, paint)
    }

    /** An `mglyph`'s image, scaled to fill the rect. The paint's color fills one that is a mask. */
    private class Picture(val bitmap: Bitmap, val rect: RectF, val paint: Paint) : Item() {
        override fun draw(canvas: Canvas) = canvas.drawBitmap(bitmap, null, rect, paint)
    }

    private val faces: List<Font?> = List(input.int) { fonts.font(input.long) }
    private val fills = HashMap<Int, Paint>()

    fun rows(): List<MathLayout.Row> = List(input.int) {
        val x = input.double
        val y = input.double
        val width = input.double
        val ascent = input.double
        val descent = input.double
        val items = ArrayList<Item>()
        repeat(input.int) { item()?.let(items::add) }
        // The core has an empty text for an attribute the element does not have.
        val elements = List(input.int) { MathLayout.Element(string().ifEmpty { null }, string().ifEmpty { null }, rect(0.0, 0.0)) }
        MathLayout.Row(x.toFloat(), -y.toFloat(), width.toFloat(), ascent.toFloat(), descent.toFloat(), items, Collections.unmodifiableList(elements))
    }

    /** The next command, or `null` for one that draws nothing here. All of it is read either way. */
    private fun item(): Item? {
        val kind = input.int
        val x = input.double
        val y = input.double
        val color = color()
        return when (kind) {
            GLYPHS -> glyphs(x, y, color)
            RECT -> Fill(rect(x, y), fill(color))
            PATH -> path(x, y, color)
            else -> {
                val image = images[string()]
                val place = rect(x, y)
                image?.let { Picture(it.drawingBitmap, place, Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply { this.color = color }) }
            }
        }
    }

    private fun glyphs(x: Double, y: Double, color: Int): Item? {
        val font = faces.getOrNull(input.int)
        val size = input.double
        val isReflected = input.int != 0
        val reflectionWidth = input.double
        val transform = DoubleArray(6) { input.double }
        // What the run covers: the row's box already has room for it.
        repeat(4) { input.double }
        val count = input.int
        val glyphs = IntArray(count) { input.int }
        // A reflected run is placed by the canvas, since its positions are mirrored about its own edge.
        val shiftX = if (isReflected) 0.0 else x
        val shiftY = if (isReflected) 0.0 else y
        val positions = FloatArray(2 * count)
        for (index in 0 until count) {
            positions[2 * index] = (input.double + shiftX).toFloat()
            positions[2 * index + 1] = -(input.double + shiftY).toFloat()
        }
        if (font == null || count == 0) return null
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG)
        paint.hinting = Paint.HINTING_OFF
        paint.textSize = size.toFloat()
        paint.color = color
        val (a, b, c, d, tx) = transform
        val ty = transform[5]
        val isIdentity = a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0 && tx == 0.0 && ty == 0.0
        // The core's (x, y) goes to (ax + cy + tx, bx + dy + ty), with y up.
        val matrix = if (isIdentity) null else Matrix().apply {
            setValues(floatArrayOf(a.toFloat(), -c.toFloat(), tx.toFloat(), -b.toFloat(), d.toFloat(), -ty.toFloat(), 0f, 0f, 1f))
        }
        val mirror = if (isReflected) floatArrayOf((x + reflectionWidth).toFloat(), -y.toFloat()) else null
        return Glyphs(font, glyphs, positions, paint, mirror, matrix)
    }

    private fun path(x: Double, y: Double, color: Int): Item? {
        val isFilled = input.int != 0
        val lineWidth = input.double.toFloat()
        var dashes = FloatArray(input.int) { input.double.toFloat() }
        val path = Path()
        repeat(input.int) {
            val verb = input.int
            val points = FloatArray(6)
            for (index in 0 until 3) {
                points[2 * index] = (input.double + x).toFloat()
                points[2 * index + 1] = -(input.double + y).toFloat()
            }
            when (verb) {
                MOVE -> path.moveTo(points[0], points[1])
                LINE -> path.lineTo(points[0], points[1])
                QUAD -> path.quadTo(points[0], points[1], points[2], points[3])
                CURVE -> path.cubicTo(points[0], points[1], points[2], points[3], points[4], points[5])
                else -> path.close()
            }
        }
        if (isFilled) return Shape(path, fill(color))
        // Android strokes a line of no width a pixel wide, where there is nothing to draw.
        if (!(lineWidth > 0)) return null
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = lineWidth
        paint.strokeCap = Paint.Cap.ROUND
        paint.strokeJoin = Paint.Join.ROUND
        paint.color = color
        if (dashes.isNotEmpty()) {
            // Android takes the lengths in pairs; an odd number of them, repeated, is the same pattern.
            if (dashes.size % 2 == 1) dashes += dashes
            paint.pathEffect = DashPathEffect(dashes, 0f)
        }
        return Shape(path, paint)
    }

    private fun color(): Int {
        val red = input.double.toFloat().coerceIn(0f, 1f)
        val green = input.double.toFloat().coerceIn(0f, 1f)
        val blue = input.double.toFloat().coerceIn(0f, 1f)
        val alpha = input.double.toFloat().coerceIn(0f, 1f)
        return Color.argb(alpha, red, green, blue)
    }

    /** One paint for each color: most of a formula is in one. */
    private fun fill(color: Int): Paint = fills.getOrPut(color) { Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color } }

    /** The next rectangle, which is from (`x`, `y`) and from its least corner, on a canvas. */
    private fun rect(x: Double, y: Double): RectF {
        val left = input.double + x
        val bottom = input.double + y
        val width = input.double
        val height = input.double
        return RectF(left.toFloat(), -(bottom + height).toFloat(), (left + width).toFloat(), -bottom.toFloat())
    }

    private fun string(): String {
        val length = input.int
        val text = String(input.array(), input.arrayOffset() + input.position(), length, Charsets.UTF_8)
        input.position(input.position() + length)
        return text
    }

    private companion object {
        // In the order of `MMLCommandKind` and `MMLPathVerb`.
        const val GLYPHS = 0
        const val RECT = 1
        const val PATH = 2
        const val MOVE = 0
        const val LINE = 1
        const val QUAD = 2
        const val CURVE = 3
        val ORIGIN = floatArrayOf(0f, 0f)
    }
}
