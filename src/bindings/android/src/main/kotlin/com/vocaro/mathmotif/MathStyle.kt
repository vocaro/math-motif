package com.vocaro.mathmotif

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.fonts.Font
import android.util.SizeF
import java.util.Locale

/** A renderer-specific image operator stretch axis; it does not itself enable stretching. */
public enum class MathImageStretchDirection { HORIZONTAL, VERTICAL }

/**
 * An `mglyph` image and its intrinsic size in the layout's units, independent of its pixel dimensions.
 * `width` and `height` in the markup override this size; a single dimension preserves its aspect
 * ratio. Percentages and unitless multiples refer to this size.
 *
 * A bitmap that is only alpha (`Bitmap.Config.ALPHA_8`) is a mask, filled with its token's color.
 * The image takes a private immutable snapshot of the pixels at construction. The source bitmap
 * may subsequently be modified or recycled, and [bitmap] returns a separate copy.
 *
 * @property stretchDirection Renderer extension for an image-only `mo`. The `mo`'s
 * `imagestretchdirection` attribute takes precedence, followed by operator text, then this source hint.
 * Direction alone never enables stretching: `stretchy="true"` remains required.
 * @property italicCorrection Physical right-side script clearance in intrinsic logical units, added to
 * the image advance. Finite values from zero through the logical width are accepted; others ignored.
 * @property topAccentAttachment Accent attachment x from the physical left image edge in intrinsic
 * logical units, accepted and ignored as the italic correction is. It is not mirrored by RTL placement.
 * Source metrics apply only to a token containing exactly one image.
 */
public class MathImage private constructor(
    bitmap: Bitmap,
    width: Float,
    height: Float,
    public val stretchDirection: MathImageStretchDirection?,
    italicCorrection: Float?,
    topAccentAttachment: Float?,
) {
    internal val drawingBitmap: Bitmap = snapshot(bitmap)

    /** An independent copy, which the caller may recycle without affecting drawing. */
    public val bitmap: Bitmap get() = snapshot(drawingBitmap)

    public val logicalSize: SizeF = if (width.isFinite() && width > 0 && height.isFinite() && height > 0) {
        SizeF(width, height)
    } else {
        SizeF(bitmap.width.toFloat(), bitmap.height.toFloat())
    }
    public val italicCorrection: Float? = italicCorrection?.takeIf { it.isFinite() && it >= 0 && it <= logicalSize.width }
    public val topAccentAttachment: Float? = topAccentAttachment?.takeIf { it.isFinite() && it >= 0 && it <= logicalSize.width }

    private fun snapshot(source: Bitmap): Bitmap {
        val config = source.config ?: Bitmap.Config.ARGB_8888
        val readableConfig = if (config == Bitmap.Config.HARDWARE) Bitmap.Config.ARGB_8888 else config
        return checkNotNull(source.copy(readableConfig, false)) { "Could not copy image pixels" }
    }

    /**
     * `scale` is pixels per unit. For example, a 40-by-20 image at scale 2 occupies 20 by 10. A
     * nonpositive or nonfinite scale, or a resulting size that is nonpositive or nonfinite, falls back
     * to one pixel per unit.
     */
    @JvmOverloads
    public constructor(
        bitmap: Bitmap,
        scale: Float = 1f,
        stretchDirection: MathImageStretchDirection? = null,
        italicCorrection: Float? = null,
        topAccentAttachment: Float? = null,
    ) : this(
        bitmap,
        if (scale.isFinite() && scale > 0) bitmap.width / scale else 0f,
        if (scale.isFinite() && scale > 0) bitmap.height / scale else 0f,
        stretchDirection, italicCorrection, topAccentAttachment,
    )

    /**
     * An explicit intrinsic size, which may have a different aspect ratio from the pixels. If either
     * dimension is nonpositive or nonfinite, both fall back to pixel dimensions.
     */
    @JvmOverloads
    public constructor(
        bitmap: Bitmap,
        logicalSize: SizeF,
        stretchDirection: MathImageStretchDirection? = null,
        italicCorrection: Float? = null,
        topAccentAttachment: Float? = null,
    ) : this(bitmap, logicalSize.width, logicalSize.height, stretchDirection, italicCorrection, topAccentAttachment)
}

/**
 * Resolves an `mglyph`'s `src` to its image.
 *
 * Layout calls it on the thread that lays out, at most once for each distinct `src` in a formula,
 * before it lays out, and passes `src` as written: resolving it against the document's base URL is
 * left to the host, and so is refusing what the document may not read, since `src` is as untrusted as
 * the markup. Returning `null` draws the `mglyph`'s `alt` text instead.
 *
 * A provider has no value to compare, so two are equal only when they are the same object: keep one
 * and reuse it, so that equal styles stay equal.
 */
public fun interface MathImageProvider {
    public fun image(source: String): MathImage?
}

/** What a layout tells of the elements that its drawing is of. A drawing is the same with each. */
public enum class MathLinks {
    /** Where the elements with an `id` or an `href` are: [MathLayout.Row.elements]. It has no links. */
    OFF,

    /** Where every element is, and a link for each thing drawn to the element that it is drawn for. */
    ELEMENTS,

    /**
     * Where every element is, and a link for each glyph, or for the glyphs that draw one character, to the part
     * of an element's text that it draws. Takes more memory than [ELEMENTS].
     */
    CHARACTERS,
}

/**
 * What a host asks of a formula.
 *
 * Lengths are in the units the host draws in, usually pixels: a size in `sp` is converted before it
 * comes here, and everything a layout reports is in the same units.
 *
 * @property fontSize The surrounding text's font size.
 * @property color An sRGB color as [android.graphics.Color] packs one.
 * @property isDisplay `display="block"` (or `displaystyle="true"` at the root).
 * @property font An OpenType MATH font, with the variation settings it was built with: one from the
 * app's assets or resources, for example. `null` uses the system's math font, Noto Sans Math, or a
 * serif where a device has none. A font without a MATH table still lays out, with built-in constants
 * and drawn stretchy operators. Keep one `Font` and reuse it: each new one is read again.
 * @property mathDeviceScale Opt-in MATH Device corrections at this fixed number of output pixels per
 * unit. `null` ignores Device records. Valid scales are 1/64 through 64; invalid values act as `null`.
 * PPEM is the nearest integer to the inherited font size times this scale. Layout geometry is fixed
 * during construction and remains the same when drawn into another canvas.
 * @property imageProvider Images for `mglyph` elements with `src`; `null` uses their `alt` text.
 * Legacy font/index glyphs resolve independently of this provider.
 * @property links What the layout tells of the elements that its drawing is of. See
 * doc/user-guide.md#links-to-the-source.
 * @property locale The language of the words that Content MathML is drawn with, such as
 * "if". The nearest `xml:lang` or `lang` in the markup counts before it. `null`, and a language without
 * words, is English. See doc/user-guide.md#the-language-of-content-mathml.
 */
public data class MathStyle @JvmOverloads constructor(
    val fontSize: Float,
    val color: Int = Color.BLACK,
    val isDisplay: Boolean = false,
    val font: Font? = null,
    val imageProvider: MathImageProvider? = null,
    val mathDeviceScale: Float? = null,
    val links: MathLinks = MathLinks.OFF,
    val locale: Locale? = null,
)
