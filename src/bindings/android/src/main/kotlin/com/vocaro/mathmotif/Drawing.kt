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
import java.util.Collections

/**
 * Turns a layout's commands, as [LayoutBytes] has read them, into what the package draws. The core's y
 * grows upward from a row's baseline and a canvas's downward, so every y changes its sign here, once.
 */
internal class Drawing(private val layout: LayoutBytes, fonts: Fonts, private val images: Map<String, MathImage>) {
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

    private val faces: List<Font?> = layout.faces.map(fonts::font)
    private val fills = HashMap<Int, Paint>()

    fun rows(): List<MathLayout.Row> = layout.rows.map { row ->
        val items = row.commands.mapNotNull(::item)
        // The core has an empty text for an attribute the element does not have.
        val elements = row.elements.map {
            val index = if (it.index >= 0) it.index.toInt() else null
            MathLayout.Element(it.id.ifEmpty { null }, it.href.ifEmpty { null }, rect(it.frame, 0.0, 0.0), index)
        }
        val links = row.links.map {
            val text = if (it.textStart >= 0) MathTextRange(it.textStart, it.textEnd) else null
            MathLayout.Link(it.element, text, rect(it.frame, 0.0, 0.0))
        }
        MathLayout.Row(
            row.x.toFloat(), -row.y.toFloat(), row.width.toFloat(), row.ascent.toFloat(), row.descent.toFloat(),
            items, Collections.unmodifiableList(elements), Collections.unmodifiableList(links),
        )
    }

    /** What draws `command`, or `null` for one that draws nothing here. */
    private fun item(command: LayoutBytes.Command): Item? {
        val color = Color.argb(
            command.alpha.toFloat().coerceIn(0f, 1f), command.red.toFloat().coerceIn(0f, 1f),
            command.green.toFloat().coerceIn(0f, 1f), command.blue.toFloat().coerceIn(0f, 1f),
        )
        return when (command) {
            is LayoutBytes.Glyphs -> glyphs(command, color)
            is LayoutBytes.Fill -> Fill(rect(command.rect, command.x, command.y), fill(color))
            is LayoutBytes.Path -> path(command, color)
            is LayoutBytes.Image -> images[command.source]?.let {
                val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply { this.color = color }
                Picture(it.drawingBitmap, rect(command.rect, command.x, command.y), paint)
            }
        }
    }

    private fun glyphs(run: LayoutBytes.Glyphs, color: Int): Item? {
        val font = faces.getOrNull(run.face)
        val count = run.glyphs.size
        if (font == null || count == 0) return null
        // A reflected run is placed by the canvas, since its positions are mirrored about its own edge.
        val shiftX = if (run.isReflected) 0.0 else run.x
        val shiftY = if (run.isReflected) 0.0 else run.y
        val positions = FloatArray(2 * count)
        for (index in 0 until count) {
            positions[2 * index] = (run.positions[2 * index] + shiftX).toFloat()
            positions[2 * index + 1] = -(run.positions[2 * index + 1] + shiftY).toFloat()
        }
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG)
        paint.hinting = Paint.HINTING_OFF
        paint.textSize = run.size.toFloat()
        paint.color = color
        val (a, b, c, d, tx) = run.transform
        val ty = run.transform[5]
        val isIdentity = a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0 && tx == 0.0 && ty == 0.0
        // The core's (x, y) goes to (ax + cy + tx, bx + dy + ty), with y up.
        val matrix = if (isIdentity) null else Matrix().apply {
            setValues(floatArrayOf(a.toFloat(), -c.toFloat(), tx.toFloat(), -b.toFloat(), d.toFloat(), -ty.toFloat(), 0f, 0f, 1f))
        }
        val mirror = if (run.isReflected) floatArrayOf((run.x + run.reflectionWidth).toFloat(), -run.y.toFloat()) else null
        return Glyphs(font, run.glyphs, positions, paint, mirror, matrix)
    }

    private fun path(drawn: LayoutBytes.Path, color: Int): Item? {
        val path = Path()
        val points = FloatArray(6)
        for (index in drawn.verbs.indices) {
            for (place in 0 until 3) {
                points[2 * place] = (drawn.points[6 * index + 2 * place] + drawn.x).toFloat()
                points[2 * place + 1] = -(drawn.points[6 * index + 2 * place + 1] + drawn.y).toFloat()
            }
            when (drawn.verbs[index]) {
                LayoutBytes.MOVE -> path.moveTo(points[0], points[1])
                LayoutBytes.LINE -> path.lineTo(points[0], points[1])
                LayoutBytes.QUAD -> path.quadTo(points[0], points[1], points[2], points[3])
                LayoutBytes.CURVE -> path.cubicTo(points[0], points[1], points[2], points[3], points[4], points[5])
                else -> path.close()
            }
        }
        if (drawn.isFilled) return Shape(path, fill(color))
        // Android strokes a line of no width a pixel wide, where there is nothing to draw.
        val lineWidth = drawn.lineWidth.toFloat()
        if (!(lineWidth > 0)) return null
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = lineWidth
        paint.strokeCap = Paint.Cap.ROUND
        paint.strokeJoin = Paint.Join.ROUND
        paint.color = color
        var dashes = FloatArray(drawn.dashes.size) { drawn.dashes[it].toFloat() }
        if (dashes.isNotEmpty()) {
            // Android takes the lengths in pairs; an odd number of them, repeated, is the same pattern.
            if (dashes.size % 2 == 1) dashes += dashes
            paint.pathEffect = DashPathEffect(dashes, 0f)
        }
        return Shape(path, paint)
    }

    /** One paint for each color: most of a formula is in one. */
    private fun fill(color: Int): Paint = fills.getOrPut(color) { Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color } }

    /** `rect`, which is from (`x`, `y`) and from its least corner, on a canvas. */
    private fun rect(rect: LayoutBytes.Rect, x: Double, y: Double): RectF {
        val left = rect.x + x
        val bottom = rect.y + y
        return RectF(left.toFloat(), -(bottom + rect.height).toFloat(), (left + rect.width).toFloat(), -bottom.toFloat())
    }

    private companion object {
        val ORIGIN = floatArrayOf(0f, 0f)
    }
}
