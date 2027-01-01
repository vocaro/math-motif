package com.vocaro.mathmotif

import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.fonts.Font
import android.graphics.fonts.FontStyle
import android.graphics.fonts.FontVariationAxis
import android.graphics.fonts.SystemFonts
import android.graphics.text.TextRunShaper
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.Charset
import kotlin.math.abs

/**
 * One font as both sides have it: Android's, which finds and draws it, and the core's, which shapes
 * and measures with the same bytes. `pointer` is a reference to the core's face.
 */
internal class Face(val font: Font, val pointer: Long)

/** What tells one font from another: where its bytes are from, which face of them it is, and its variation settings. */
internal data class FontKey(val source: Int, val index: Int, val axes: String) {
    constructor(font: Font) : this(font.sourceIdentifier, font.ttcIndex, settings(font.axes.orEmpty().asList()))

    companion object {
        /**
         * The settings that have an effect, the same for the same settings: in the order of their tags, with one
         * zero, and without those that are not finite.
         */
        fun settings(axes: List<FontVariationAxis>): String =
            // To add zero makes a negative one positive.
            axes.filter { it.styleValue.isFinite() }.sortedBy { it.tag }.joinToString { "${it.tag}=${it.styleValue + 0f}" }
    }
}

/** Where the tables of one face of a font file are. */
internal class FontTables private constructor(private val buffer: ByteBuffer, private val tables: Map<Int, Table>) {
    private data class Table(val offset: Int, val length: Int)

    fun has(name: String): Boolean = tables.containsKey(tag(name))

    /** The `head` table's, or 1000 for a font that does not say. */
    val unitsPerEm: Int
        get() = try {
            tables[tag("head")]?.let { buffer.getShort(it.offset + 18).toInt() and 0xFFFF }?.takeIf { it in 16..16384 } ?: 1000
        } catch (_: IndexOutOfBoundsException) {
            1000
        }

    /** The `OS/2` table's width class, in percent of the normal width. */
    val width: Float
        get() = try {
            val percent = floatArrayOf(50f, 62.5f, 75f, 87.5f, 100f, 112.5f, 125f, 150f, 200f)
            tables[tag("OS/2")]?.let { percent.getOrNull((buffer.getShort(it.offset + 6).toInt() and 0xFFFF) - 1) } ?: 100f
        } catch (_: IndexOutOfBoundsException) {
            100f
        }

    /** The least and the greatest value of each axis of a variable font. */
    val axes: Map<String, ClosedFloatingPointRange<Float>>
        get() = try {
            tables[tag("fvar")]?.let { table ->
                val first = table.offset + (buffer.getShort(table.offset + 4).toInt() and 0xFFFF)
                val count = buffer.getShort(table.offset + 8).toInt() and 0xFFFF
                val size = buffer.getShort(table.offset + 10).toInt() and 0xFFFF
                (0 until count.coerceAtMost(64)).associate { index ->
                    val record = first + size * index
                    val name = String(CharArray(4) { Char(buffer.get(record + it).toInt() and 0xFF) })
                    name to buffer.getInt(record + 4) / 65536f..buffer.getInt(record + 12) / 65536f
                }
            }.orEmpty()
        } catch (_: IndexOutOfBoundsException) {
            emptyMap()
        }

    /** Exact names of this face from its OpenType name table (including localized names). */
    fun names(): FontNames? {
        val table = tables[tag("name")] ?: return null
        if (table.offset < 0 || table.length < 6 || table.offset > buffer.limit() - table.length) return null
        val nameTable = buffer.duplicate().apply {
            position(table.offset)
            limit(table.offset + table.length)
        }.slice().order(ByteOrder.BIG_ENDIAN)
        try {
            val count = nameTable.getShort(2).toInt() and 0xFFFF
            val strings = nameTable.getShort(4).toInt() and 0xFFFF
            if (6 + 12 * count > strings || strings > table.length) return null
            val names = HashMap<Int, MutableSet<String>>()
            for (index in 0 until count) {
                val record = 6 + 12 * index
                val platform = nameTable.getShort(record).toInt() and 0xFFFF
                val encoding = nameTable.getShort(record + 2).toInt() and 0xFFFF
                val kind = nameTable.getShort(record + 6).toInt() and 0xFFFF
                if (kind !in listOf(1, 4, 6, 16)) continue
                val charset = when {
                    platform == 0 || platform == 3 && encoding in listOf(0, 1, 10) -> Charsets.UTF_16BE
                    platform == 1 && encoding == 0 && Charset.isSupported("x-MacRoman") -> Charset.forName("x-MacRoman")
                    else -> continue
                }
                val length = nameTable.getShort(record + 8).toInt() and 0xFFFF
                val offset = strings + (nameTable.getShort(record + 10).toInt() and 0xFFFF)
                if (offset > table.length - length) continue
                val bytes = ByteArray(length)
                nameTable.duplicate().apply { position(offset); get(bytes) }
                val name = String(bytes, charset)
                if (name.isNotEmpty()) names.getOrPut(kind) { HashSet() }.add(name)
            }
            return FontNames(names[6].orEmpty(), names[4].orEmpty(), names[1].orEmpty(), names[16].orEmpty())
        } catch (_: IllegalArgumentException) {
            return null
        } catch (_: IndexOutOfBoundsException) {
            return null
        } catch (_: java.nio.BufferUnderflowException) {
            return null
        }
    }

    companion object {
        /** A table's or an axis's tag as a big-endian number. */
        fun tag(name: String): Int = name.fold(0) { tag, character -> tag shl 8 or (character.code and 0xFF) }

        /** `null` for bytes that are no font file. */
        fun of(font: Font): FontTables? {
            try {
                val buffer = font.buffer.duplicate().order(ByteOrder.BIG_ENDIAN)
                var start = 0
                if (buffer.getInt(0) == tag("ttcf")) {
                    if (font.ttcIndex !in 0 until buffer.getInt(8)) return null
                    start = buffer.getInt(12 + 4 * font.ttcIndex)
                }
                val count = buffer.getShort(start + 4).toInt() and 0xFFFF
                val tables = HashMap<Int, Table>()
                for (index in 0 until count) {
                    val record = start + 12 + 16 * index
                    tables[buffer.getInt(record)] = Table(buffer.getInt(record + 8), buffer.getInt(record + 12))
                }
                return FontTables(buffer, tables)
            } catch (_: IndexOutOfBoundsException) {
                return null
            }
        }
    }
}

/** Legacy family names can identify individual styles; typographic names group all their faces. */
internal data class FontNames(val postScript: Set<String>, val full: Set<String>, val family: Set<String>, val typographicFamily: Set<String>) {
    val families: Set<String> get() = typographicFamily.ifEmpty { family }
}

/** An installed face and the names and style by which an mglyph can request it. */
private class InstalledFace(val font: Font, val names: FontNames, width: Float, private val axes: Map<String, ClosedFloatingPointRange<Float>>) {
    val style = FaceStyle(
        font.style.weight.toFloat(),
        // An instance's own width is not in the font's table.
        font.axes.orEmpty().firstOrNull { it.tag == "wdth" }?.styleValue ?: width,
        font.style.slant == FontStyle.FONT_SLANT_ITALIC,
    )

    /** Made once each, of which there are few: a weight is 400, 700 or that of an installed face. */
    private val instances = HashMap<FaceStyle, Font?>()

    /**
     * The styles that a variable font has at this weight and Android does not list, since it lists the font once:
     * upright if the font is, and italic by an axis.
     */
    fun variations(weight: Float): List<FaceStyle> {
        val reached = axes["wght"]?.let { weight.coerceIn(it.start, maxOf(it.start, it.endInclusive)) }
        val upright = style.copy(weight = reached ?: style.weight)
        return listOfNotNull(upright.takeIf { reached != null }, upright.copy(italic = true).takeIf { !style.italic && slant != null })
    }

    /** The font in one of its `variations`. */
    fun instance(wanted: FaceStyle): Font? = synchronized(instances) {
        instances.getOrPut(wanted) {
            val settings = font.axes.orEmpty().associateTo(LinkedHashMap()) { it.tag to it.styleValue }
            if ("wght" in axes) settings["wght"] = wanted.weight
            if (wanted.italic && !style.italic) slant?.let { settings[it.first] = it.second }
            try {
                Font.Builder(font).setFontVariationSettings(settings.map { FontVariationAxis(it.key, it.value) }.toTypedArray())
                    .setWeight(wanted.weight.toInt()).setSlant(if (wanted.italic) FontStyle.FONT_SLANT_ITALIC else FontStyle.FONT_SLANT_UPRIGHT)
                    .build()
            } catch (_: java.io.IOException) {
                null
            }
        }
    }

    /** The axis that makes an upright font slant, and its value. An angle is counterclockwise. */
    private val slant: Pair<String, Float>?
        get() = axes["ital"]?.takeIf { it.endInclusive >= 1 }?.let { "ital" to 1f }
            ?: axes["slnt"]?.takeIf { it.start < 0 }?.let { "slnt" to maxOf(it.start, -14f) }
}

/**
 * What tells a face of a family from the others: its weight from 1 to 1000, its width in percent of the normal
 * one, and whether it is italic. The choice among them is that of the core's `font/named.rs`.
 */
internal data class FaceStyle(val weight: Float, val width: Float, val italic: Boolean) {
    private val bold: Boolean get() = weight >= FontStyle.FONT_WEIGHT_SEMI_BOLD

    companion object {
        /**
         * Of the faces that have a family's name, the one that the name alone stands for: of normal width, upright
         * and of regular weight, or the nearest to that, in this order. The first of equals.
         */
        fun plainest(faces: List<FaceStyle>): Int? = faces.indices.minWithOrNull(
            compareBy({ abs(faces[it].width - 100) }, { faces[it].italic }, { abs(faces[it].weight - FontStyle.FONT_WEIGHT_NORMAL) }),
        )

        /**
         * The face of `family` that has the styles asked for and is otherwise as `named` is: as wide, and bold or
         * italic if `named` is. `null` when `named` is to be used: it has the styles, or no face has them all.
         */
        fun styled(family: List<FaceStyle>, named: FaceStyle, bold: Boolean, italic: Boolean): Int? {
            if ((named.bold || !bold) && (named.italic || !italic)) return null
            val weight = if (bold && !named.bold) FontStyle.FONT_WEIGHT_BOLD.toFloat() else named.weight
            return family.indices.filter {
                family[it].width == named.width && family[it].italic == (italic || named.italic) && (family[it].bold || !(bold || named.bold))
                // Of two as near, the lighter.
            }.minWithOrNull(compareBy({ abs(family[it].weight - weight) }, { family[it].weight }))
        }
    }
}

/**
 * Measures the glyphs of a font that has pictures in place of outlines, or layers of color, which the
 * core does not read: Android draws them, so Android says what they cover.
 */
internal class InkMeasurer(private val font: Font, private val unitsPerEm: Float) {
    /** What `glyph` covers in design units with y up: x, y, width and height. `null` for nothing. */
    fun ink(glyph: Int): FloatArray? {
        val paint = Paint()
        paint.textSize = unitsPerEm
        paint.hinting = Paint.HINTING_OFF
        val box = RectF()
        font.getGlyphBounds(glyph, paint, box)
        if (box.isEmpty) return null
        return floatArrayOf(box.left, -box.bottom, box.width(), box.height())
    }
}

/**
 * The system's fonts: its math font, and those it falls back to for characters a formula's math font
 * lacks. The core asks through `Native.faceFor` and `Native.faceNamed`, from any thread that lays out. The
 * core's fonts that ask this object refer to it, and its faces are released once nothing does.
 */
internal class FontLibrary {
    private val lock = Any()

    /** One face for each font, kept: there are no more than the system has installed. */
    private val faces = HashMap<FontKey, Face?>()
    private val fonts = HashMap<Long, Font>()
    private val characters = HashMap<Int, Face?>()
    private data class NamedKey(val name: String, val bold: Boolean, val italic: Boolean)
    private val named = HashMap<NamedKey, Face?>()

    /** The core's faces, apart from this object so that they can be released after it. */
    private val pointers = ArrayList<Long>()

    init {
        val pointers = pointers
        Owned.by(this) { pointers.forEach(Native::faceRelease) }
    }

    /** Shapes with the system's default font and what follows it. Its own lock guards it. */
    private val paint = Paint()

    /** Android's font for a face that this library answered with. */
    fun font(face: Long): Font? = synchronized(lock) { fonts[face] }

    /** The core's face of the system's font for `character`, or zero when no font has it. */
    fun faceFor(character: Int): Long {
        synchronized(lock) {
            if (characters.containsKey(character)) return characters[character]?.pointer ?: 0
        }
        val isScalar = Character.isValidCodePoint(character) && character !in 0xD800..0xDFFF
        val face = if (isScalar) fallback(String(Character.toChars(character)))?.let(::face) else null
        synchronized(lock) {
            if (characters.size >= 4_096) characters.clear()
            characters[character] = face
        }
        return face?.pointer ?: 0
    }

    /** The font the system draws `text` with. Glyph zero is the box it draws for a character no font has, as the core does without a face. */
    private fun fallback(text: String): Font? = synchronized(paint) {
        val glyphs = TextRunShaper.shapeTextRun(text, 0, text.length, 0, text.length, 0f, 0f, false, paint)
        if (glyphs.glyphCount() == 0 || glyphs.getGlyphId(0) == 0) null else glyphs.getFont(0)
    }

    /**
     * The core's face of the installed font that text or an `mglyph` asks for by name, by the rule of
     * `MMLFallback.face_named` in the C header, or zero. `name` is one font's name as the core hands it over:
     * bounded, without the quotes or the space around it, and never a CSS list or an escaped CSS string.
     */
    fun faceNamed(name: String, bold: Boolean, italic: Boolean): Long {
        val key = NamedKey(name, bold, italic)
        synchronized(lock) {
            if (named.containsKey(key)) return named[key]?.pointer ?: 0
        }
        val face = selectNamed(name, bold, italic)?.let(::face)
        synchronized(lock) {
            if (named.size >= 128) named.clear()
            named[key] = face
        }
        return face?.pointer ?: 0
    }

    /** Whether one of the names is `name` in upper or lower case, as CSS compares them. */
    private fun Set<String>.has(name: String) = any { it.equals(name, ignoreCase = true) }

    private fun selectNamed(name: String, bold: Boolean, italic: Boolean): Font? {
        val found = installedFaces.filter { it.names.postScript.has(name) }
            .ifEmpty { installedFaces.filter { it.names.full.has(name) } }
            .ifEmpty { installedFaces.filter { it.names.family.has(name) || it.names.typographicFamily.has(name) } }
        // Android 12 can list Roboto at 300 and 500 but omit the regular instance between them.
        val candidates = found.map { it to it.style } + found.flatMap { face -> face.variations(400f).map { face to it } }
        val (named, base) = candidates[FaceStyle.plainest(candidates.map { it.second }) ?: return null]
        val regular = if (base == named.style) named.font else named.instance(base) ?: return null
        if (!bold && !italic) return regular
        val family = installedFaces.filter { it.names.families.any(named.names.families::contains) }
        val weight = if (bold) FontStyle.FONT_WEIGHT_BOLD.toFloat() else base.weight
        // Those that Android lists come first, and are taken before an instance that is as near.
        val faces = family.map { it to it.style } + family.flatMap { face -> face.variations(weight).map { face to it } }
        val (face, style) = FaceStyle.styled(faces.map { it.second }, base, bold, italic)?.let(faces::get) ?: return regular
        return (if (style == face.style) face.font else face.instance(style)) ?: regular
    }

    private fun face(font: Font): Face? {
        val key = FontKey(font)
        synchronized(lock) {
            if (faces.containsKey(key)) return faces[key]
        }
        val made = make(font)
        synchronized(lock) {
            // Another thread may have been first.
            if (faces.containsKey(key)) {
                made?.let { Native.faceRelease(it.pointer) }
                return faces[key]
            }
            faces[key] = made
            if (made != null) {
                fonts[made.pointer] = made.font
                pointers.add(made.pointer)
            }
            return made
        }
    }

    companion object {
        /** Tables of glyphs that the core cannot measure. */
        private val unread = listOf("CBDT", "sbix", "COLR", "SVG ")

        // Parse the name of each actual face once, including faces of the same TTC and variable instances.
        private val installedFaces by lazy {
            SystemFonts.getAvailableFonts().mapNotNull { font ->
                FontTables.of(font)?.let { tables -> tables.names()?.let { InstalledFace(font, it, tables.width, tables.axes) } }
            }.sortedWith(compareBy({ it.font.file?.path.orEmpty() }, { it.font.ttcIndex }, { FontKey(it.font).axes }))
        }

        /**
         * The font formulas are laid out with when a style names none: the system's math font, which is
         * Noto Sans Math, and where a device has none, its serif.
         */
        val mathFont: Font? by lazy {
            val installed = SystemFonts.getAvailableFonts()
            // Most devices name the file for what it is, which saves reading every font's tables.
            val likely = installed.filter { it.file?.name?.contains("Math", ignoreCase = true) == true }
            (likely.asSequence() + installed.asSequence()).firstOrNull { FontTables.of(it)?.has("MATH") == true } ?: serif()
        }

        private fun serif(): Font? {
            val serif = Paint()
            serif.typeface = Typeface.SERIF
            val glyphs = TextRunShaper.shapeTextRun("x", 0, 1, 0, 1, 0f, 0f, false, serif)
            return if (glyphs.glyphCount() > 0) glyphs.getFont(0) else null
        }

        /** The core's face of `font`, with a reference for the caller to release. `null` when the core cannot read it. */
        fun make(font: Font): Face? {
            val tables = FontTables.of(font) ?: return null
            val axes = font.axes.orEmpty()
            val tags = IntArray(axes.size) { FontTables.tag(axes[it].tag) }
            val values = DoubleArray(axes.size) { axes[it].styleValue.toDouble() }
            val measurer = if (unread.any(tables::has)) InkMeasurer(font, tables.unitsPerEm.toFloat()) else null
            val pointer = Native.faceNew(font.buffer, font.ttcIndex, tags, values, measurer)
            return if (pointer == 0L) null else Face(font, pointer)
        }
    }
}

/**
 * The fonts a formula is laid out with: the math font, and those Android falls back to for characters
 * it lacks. `pointer` is the core's `MMLFonts`, freed after this object is.
 */
internal class Fonts private constructor(private val primary: Face, private val library: FontLibrary, val pointer: Long) {
    /** Android's font for a face of a layout with these fonts. */
    fun font(face: Long): Font? = if (face == primary.pointer) primary.font else library.font(face)

    companion object {
        /** The 16 that were used last. */
        private val cache = object : LinkedHashMap<FontKey, Fonts>(16, 0.75f, true) {
            override fun removeEldestEntry(eldest: MutableMap.MutableEntry<FontKey, Fonts>?): Boolean = size > 16
        }

        /** What the fonts in the cache fall back to. Another takes its place when the cache is emptied. */
        private var library = FontLibrary()

        /** Lets go of the fonts that are kept for the next layout. Those in use are freed after their last user. */
        fun emptyCache() {
            synchronized(cache) {
                cache.clear()
                library = FontLibrary()
            }
        }

        /** The fonts whose math font is `font`, or the system's for `null`. `null` when the core cannot read it. */
        fun with(font: Font?): Fonts? {
            val chosen = font ?: FontLibrary.mathFont ?: return null
            val key = FontKey(chosen)
            val library = synchronized(cache) {
                cache[key]?.let { return it }
                library
            }
            val primary = FontLibrary.make(chosen) ?: return null
            val face = primary.pointer
            val pointer = Native.fontsNew(face, library)
            if (pointer == 0L) {
                Native.faceRelease(face)
                return null
            }
            val fonts = Fonts(primary, library, pointer)
            Owned.by(fonts) {
                Native.fontsFree(pointer)
                Native.faceRelease(face)
            }
            return synchronized(cache) {
                // What was made before the cache was emptied is not for a layout after it. And another thread may
                // have been first. Then these are freed once nothing uses them.
                if (library !== this.library) fonts else cache.getOrPut(key) { fonts }
            }
        }
    }
}
