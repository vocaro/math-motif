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
private data class InstalledFace(val font: Font, val names: FontNames) {
    val bold: Boolean get() = font.style.weight >= FontStyle.FONT_WEIGHT_BOLD
    val italic: Boolean get() = font.style.slant == FontStyle.FONT_SLANT_ITALIC

    fun distanceTo(weight: Int): Int = kotlin.math.abs(font.style.weight - weight)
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
     * The core's face of the installed font with this PostScript, full or family name, in
     * upper or lower case, for text in a CSS `font-family` or a `fontfamily` and for an `mglyph` with `fontfamily` and `index`, or zero. Inherited traits are used only when an
     * installed face of that family has them. `name` is one font's name as the core hands it over:
     * bounded, without the quotes or the space around it, and never a CSS list or an escaped CSS string.
     */
    fun faceNamed(name: String, bold: Boolean, italic: Boolean): Long {
        val key = NamedKey(name, bold, italic)
        synchronized(lock) {
            if (named.containsKey(key)) return named[key]?.pointer ?: 0
        }
        val face = selectNamed(name, bold, italic)?.font?.let(::face)
        synchronized(lock) {
            if (named.size >= 128) named.clear()
            named[key] = face
        }
        return face?.pointer ?: 0
    }

    private fun Set<String>.has(name: String) = any { it.equals(name, ignoreCase = true) }

    private fun selectNamed(name: String, bold: Boolean, italic: Boolean): InstalledFace? {
        val normal = compareBy<InstalledFace>({ it.italic }, { it.distanceTo(FontStyle.FONT_WEIGHT_NORMAL) })
        val base = installedFaces.filter { it.names.postScript.has(name) }.minWithOrNull(normal)
            ?: installedFaces.filter { it.names.full.has(name) }.minWithOrNull(normal)
            ?: installedFaces.filter { it.names.family.has(name) || it.names.typographicFamily.has(name) }.minWithOrNull(normal)
            ?: return null
        if (!bold && !italic) return base
        val targetWeight = if (bold) FontStyle.FONT_WEIGHT_BOLD else base.font.style.weight
        return installedFaces.filter {
            it.names.families.any(base.names.families::contains) && (!bold || it.bold) && (!italic || it.italic)
        }.minWithOrNull(compareBy({ it.italic != (italic || base.italic) }, { it.distanceTo(targetWeight) })) ?: base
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
                FontTables.of(font)?.names()?.let { InstalledFace(font, it) }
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
