package com.vocaro.mathmotif

import java.nio.ByteBuffer

/**
 * The Rust core that does the package's work, through the JNI layer in `src/main/jni`, which says what
 * each function takes and gives. A pointer of the core's is a `Long`, zero for none.
 *
 * Kotlin's `internal` is public in the class file, so each member is `@JvmSynthetic`, which hides it from Java.
 * The JNI layer finds a synthetic method as any other.
 */
internal object Native {
    /** The version of the core's C interface that this package is written for: the header's `MML_ABI_VERSION`. */
    @JvmSynthetic
    const val INTERFACE_VERSION = 13

    init {
        System.loadLibrary("math_motif")
        // Each an error, as for a library that does not load: no formula can be read, laid out or spoken.
        unregistered()?.let { throw UnsatisfiedLinkError(undeclared(it)) }
        mismatch(abiVersion())?.let { throw UnsatisfiedLinkError(it) }
        countMismatch(wordCount(), phraseCount())?.let { throw UnsatisfiedLinkError(it) }
    }

    /** Why this package cannot use a library with `version` of the interface, or null when it can. */
    @JvmSynthetic
    fun mismatch(version: Int): String? = if (version == INTERFACE_VERSION) null else
        "libmath_motif.so has version $version of its C interface, and this package needs version $INTERFACE_VERSION. $SAME_SOURCES"

    /** Why this package cannot use a library that has `method`, a name and a JNI signature, for a function of this object. */
    @JvmSynthetic
    fun undeclared(method: String): String =
        "libmath_motif.so has the method $method, which this package does not declare with that signature. $SAME_SOURCES"

    /**
     * Why this package cannot use a library with this many words and phrases for a vocabulary, or null
     * when it can: the library reads and writes as many words as it has, whatever [MathWord] has.
     */
    @JvmSynthetic
    fun countMismatch(words: Int, phrases: Int): String? =
        if (words == MathWord.entries.size && phrases == MathPhrase.entries.size) null else
            "libmath_motif.so has $words words and $phrases phrases for a vocabulary, and this package has " +
                "${MathWord.entries.size} words and ${MathPhrase.entries.size} phrases. $SAME_SOURCES"

    private const val SAME_SOURCES = "Package the library that scripts/build-android.sh builds from the same sources."

    /**
     * The name and the JNI signature of a function that the library has and this object does not declare
     * so, or null: the library registers each of its functions when it loads.
     */
    @JvmSynthetic @JvmStatic external fun unregistered(): String?

    @JvmSynthetic @JvmStatic external fun abiVersion(): Int

    /** How many words and phrases the library has: `mml_word_count` and `mml_phrase_count`. */
    @JvmSynthetic @JvmStatic external fun wordCount(): Int
    @JvmSynthetic @JvmStatic external fun phraseCount(): Int

    /** The header's `MML_LIMIT_DEPTH`, `MML_LIMIT_NODES` and `MML_LIMIT_MARKUP_BYTES`, for [MathLimits]. */
    @JvmSynthetic @JvmStatic external fun limitDepth(): Int
    @JvmSynthetic @JvmStatic external fun limitNodes(): Int
    @JvmSynthetic @JvmStatic external fun limitMarkupBytes(): Int

    /** The parsed tree as [Tree.decode] reads it. Throws a [MathLayoutException]. */
    @JvmSynthetic @JvmStatic external fun parse(data: ByteArray): ByteArray
    @JvmSynthetic @JvmStatic external fun parseLatex(data: ByteArray): ByteArray

    /**
     * As [parse] and [parseLatex], and gives `places` an `MMLSource` of the core's, which [sourceFree] frees, and
     * then the place of what is at fault, -1 for none. Places are in UTF-16 units. What it throws comes with
     * no source.
     */
    @JvmSynthetic @JvmStatic external fun parseWithSource(data: ByteArray, isLatex: Boolean, places: LongArray): ByteArray

    @JvmSynthetic @JvmStatic external fun sourceFree(source: Long)

    /** Where the element at `element`, or its text from `start` to `end`, is in the markup: a start and an end. Null for none. */
    @JvmSynthetic @JvmStatic external fun sourceElement(source: Long, element: Int): LongArray?
    @JvmSynthetic @JvmStatic external fun sourceText(source: Long, element: Int, start: Int, end: Int): LongArray?

    /** An `MMLTree` of the core's, which [Tree.handed] fills and frees. */
    @JvmSynthetic @JvmStatic external fun treeNew(): Long
    @JvmSynthetic @JvmStatic external fun treeFree(tree: Long)

    /** Has the elements keep their places in the app's tree: before the first [treeOpen]. */
    @JvmSynthetic @JvmStatic external fun treeKeepPlaces(tree: Long)

    /** Counts `count` elements that are not offered. False when the rest need not be counted. */
    @JvmSynthetic @JvmStatic external fun treePassOver(tree: Long, count: Int): Boolean

    /** Offers the tree the next element in document order. False when the tree needs no more of it. */
    @JvmSynthetic @JvmStatic external fun treeOpen(tree: Long, name: String): Boolean

    /** Gives the element that is open its attributes, a name and then its value for each, and its text. */
    @JvmSynthetic @JvmStatic external fun treeFill(tree: Long, attributes: Array<String>, text: String)

    /** Places the element that is open, an `malignmark`, in its token's text, in UTF-16 units. */
    @JvmSynthetic @JvmStatic external fun treeSetTokenTextOffset(tree: Long, offset: Long)

    /** Whether the element that is open takes another child. */
    @JvmSynthetic @JvmStatic external fun treeWantsChild(tree: Long): Boolean
    @JvmSynthetic @JvmStatic external fun treeClose(tree: Long)

    /**
     * The name of the bound on what is handed over that kept the tree from having all that matters, for
     * [limit]: such a tree is not laid out. Empty for a tree that has it all.
     */
    @JvmSynthetic @JvmStatic external fun treeExceeded(tree: Long): String?

    /** The bound that the core names so: "text-length" is [MathLimit.TEXT_LENGTH]. Null for no name of one. */
    @JvmSynthetic
    fun limit(name: String?): MathLimit? = MathLimit.entries.find { it.name.lowercase().replace('_', '-') == name }

    /** The `src`s of the tree's `mglyph`s, each once, in the markup's order. */
    @JvmSynthetic @JvmStatic external fun treeSources(tree: Long): Array<String>?

    /** Which face of the font file in `buffer` has this PostScript name, or -1. */
    @JvmSynthetic @JvmStatic external fun fontIndexNamed(buffer: ByteBuffer, name: String): Int

    @JvmSynthetic @JvmStatic external fun faceNew(buffer: ByteBuffer, index: Int, tags: IntArray, values: DoubleArray, measurer: Any?): Long

    @JvmSynthetic @JvmStatic external fun faceRelease(face: Long)

    @JvmSynthetic @JvmStatic external fun fontsNew(face: Long, fallback: Any): Long

    @JvmSynthetic @JvmStatic external fun fontsFree(fonts: Long)

    /**
     * The layout as [LayoutBytes] reads it. Throws a [MathLayoutException]. Gives `boxes`, unless it is null,
     * the `MMLElementBoxes` of the layout, which [elementBoxesFree] frees: zero for a layout without
     * elements, and for one that is not returned.
     */
    @JvmSynthetic @JvmStatic external fun layout(
        tree: Long, fonts: Long, fontSize: Double, color: Int, isDisplay: Boolean, hasScriptForms: Boolean, deviceScale: Double,
        sources: Array<String>, images: DoubleArray, maximumWidth: Double, firstRowMaximumWidth: Double, links: Int,
        locale: String?, boxes: LongArray?,
    ): ByteArray

    @JvmSynthetic @JvmStatic external fun elementBoxesFree(boxes: Long)

    /**
     * The elements no farther than `distance` from a point, y upward: for each its row, its place among the
     * elements of that row, and how far it is. `count` is how many boxes there are.
     */
    @JvmSynthetic @JvmStatic external fun carets(boxes: Long): DoubleArray
    @JvmSynthetic @JvmStatic external fun nearestCaret(boxes: Long, x: Double, y: Double, preferRight: Boolean): Int
    @JvmSynthetic @JvmStatic external fun selectionRects(boxes: Long, anchor: Int, focus: Int): DoubleArray

    @JvmSynthetic @JvmStatic external fun elementsAt(boxes: Long, x: Double, y: Double, distance: Double, count: Int): DoubleArray?

    /** A catalog that has only weak references to `vocabularies`: hold them while [read] uses it. */
    @JvmSynthetic @JvmStatic external fun catalogNew(
        vocabularies: Array<Any>, languages: Array<String>, words: Array<String>, accentsBefore: IntArray, ordinals: Array<Array<String>>,
    ): Long

    @JvmSynthetic @JvmStatic external fun builtinVocabulary(language: String): Array<String>?
    @JvmSynthetic @JvmStatic external fun builtinCompose(language: String, phrase: Int, parts: Array<String>, number: Long, flag: Boolean): String

    @JvmSynthetic @JvmStatic external fun catalogFree(catalog: Long)

    @JvmSynthetic @JvmStatic external fun languages(catalog: Long): Array<String>?

    /**
     * The reading, the tag of the vocabulary it is in, and the name of the bound that it or the tree leaves
     * something out for, empty for none. `blanks` has the `id` of each blank with words and the words, in turn.
     */
    @JvmSynthetic @JvmStatic external fun read(tree: Long, locale: String, catalog: Long, blanks: Array<String>): Array<String>?

    // What the JNI layer calls. Any thread may, and several at once. An exception from one ends the call
    // that led to it, `parse`, `layout` or `read`, which throws it.

    /**
     * The exception for an `MMLStatus` that came without a result. A status that the core does not answer
     * this package with, such as that of a missing argument, is a defect.
     */
    @JvmSynthetic @JvmStatic
    fun failure(status: Int, detail: String?): Throwable {
        return when (status) {
            1 -> MathLayoutException.Unsupported(detail ?: "")
            2 -> MathLayoutException.LimitExceeded(limit(detail) ?: return MathLayoutException.Internal())
            3 -> MathLayoutException.InvalidMarkup(detail ?: "")
            6 -> MathLayoutException.FontUnavailable()
            7 -> MathLayoutException.ParserUnavailable(detail ?: "")
            else -> MathLayoutException.Internal()
        }
    }

    /** The document `data` as UTF-8, from the legacy encoding that its XML declaration names, or null. */
    @JvmSynthetic @JvmStatic
    fun decode(name: String, data: ByteArray): ByteArray? = markupInUtf8(name, data)

    @JvmSynthetic @JvmStatic
    fun faceFor(source: Any, character: Int): Long = (source as FontLibrary).faceFor(character)

    @JvmSynthetic @JvmStatic
    fun faceNamed(source: Any, name: String, isBold: Boolean, isItalic: Boolean): Long = (source as FontLibrary).faceNamed(name, isBold, isItalic)

    @JvmSynthetic @JvmStatic
    fun ink(measurer: Any, glyph: Int): FloatArray? = (measurer as InkMeasurer).ink(glyph)

    @JvmSynthetic @JvmStatic
    fun compose(vocabulary: Any, phrase: Int, parts: Array<String>, number: Long, flag: Boolean): String {
        // The library has the phrases of this package, which `countMismatch` holds it to, so another number is a defect.
        val known = MathPhrase.entries.getOrNull(phrase) ?: throw IllegalArgumentException("No MathPhrase has the number $phrase")
        return (vocabulary as MathVocabulary).compose(known, parts.asList(), number, flag)
    }
}
