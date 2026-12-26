package com.vocaro.mathmotif

import java.lang.ref.PhantomReference
import java.lang.ref.ReferenceQueue
import java.nio.ByteBuffer

/**
 * The Rust core that does the package's work, through the JNI layer in `src/main/jni`, which says what
 * each function takes and gives. A pointer of the core's is a `Long`, zero for none.
 */
internal object Native {
    /** The version of the core's C interface that this package is written for: the header's `MML_ABI_VERSION`. */
    const val INTERFACE_VERSION = 5

    /** What the loaded library was built with, as `MMLFeature`s. */
    private val features: Int

    init {
        System.loadLibrary("math_motif")
        // Each an error, as for a library that does not load: no formula can be read, laid out or spoken.
        unregistered()?.let { throw UnsatisfiedLinkError(undeclared(it)) }
        mismatch(abiVersion())?.let { throw UnsatisfiedLinkError(it) }
        countMismatch(wordCount(), phraseCount())?.let { throw UnsatisfiedLinkError(it) }
        features = features()
    }

    /** Why this package cannot use a library with `version` of the interface, or null when it can. */
    fun mismatch(version: Int): String? = if (version == INTERFACE_VERSION) null else
        "libmath_motif.so has version $version of its C interface, and this package needs version $INTERFACE_VERSION. $SAME_SOURCES"

    /** Why this package cannot use a library that has `method`, a name and a JNI signature, for a function of this object. */
    fun undeclared(method: String): String =
        "libmath_motif.so has the method $method, which this package does not declare with that signature. $SAME_SOURCES"

    /**
     * Why this package cannot use a library with this many words and phrases for a vocabulary, or null
     * when it can: the library reads and writes as many words as it has, whatever [MathWord] has.
     */
    fun countMismatch(words: Int, phrases: Int): String? =
        if (words == MathWord.entries.size && phrases == MathPhrase.entries.size) null else
            "libmath_motif.so has $words words and $phrases phrases for a vocabulary, and this package has " +
                "${MathWord.entries.size} words and ${MathPhrase.entries.size} phrases. $SAME_SOURCES"

    private const val SAME_SOURCES = "Package the library that scripts/build-android.sh builds from the same sources."

    /** Whether the core's own parser reads MathML: `MML_FEATURE_MATHML`. */
    val hasMathMLParser: Boolean get() = features and 1 != 0

    /** Whether Android's parser reads MathML, on what [decodeMarkup] gives: `MML_FEATURE_NATIVE_XML`. */
    val hasPlatformParser: Boolean get() = features and 16 != 0

    /**
     * The name and the JNI signature of a function that the library has and this object does not declare
     * so, or null: the library registers each of its functions when it loads.
     */
    @JvmStatic external fun unregistered(): String?

    @JvmStatic external fun abiVersion(): Int

    /** How many words and phrases the library has: `mml_word_count` and `mml_phrase_count`. */
    @JvmStatic external fun wordCount(): Int
    @JvmStatic external fun phraseCount(): Int
    @JvmStatic external fun features(): Int

    /** The header's `MML_LIMIT_DEPTH`, `MML_LIMIT_NODES` and `MML_LIMIT_MARKUP_BYTES`, for [MathLimits]. */
    @JvmStatic external fun limitDepth(): Int
    @JvmStatic external fun limitNodes(): Int
    @JvmStatic external fun limitMarkupBytes(): Int

    /** The parsed tree as [Tree.decode] reads it. Throws a [MathLayoutException]. */
    @JvmStatic external fun parse(data: ByteArray): ByteArray
    @JvmStatic external fun parseLatex(data: ByteArray): ByteArray

    /** An `MMLTree` of the core's, which [Tree.handed] fills and frees. */
    @JvmStatic external fun treeNew(): Long
    @JvmStatic external fun treeFree(tree: Long)

    /** Offers the tree the next element in document order. False when the tree needs no more of it. */
    @JvmStatic external fun treeOpen(tree: Long, name: String): Boolean

    /** Gives the element that is open its attributes, a name and then its value for each, and its text. */
    @JvmStatic external fun treeFill(tree: Long, attributes: Array<String>, text: String)

    /** Places the element that is open, an `malignmark`, in its token's text, in UTF-16 units. */
    @JvmStatic external fun treeSetTokenTextOffset(tree: Long, offset: Long)

    /** Whether the element that is open takes another child. */
    @JvmStatic external fun treeWantsChild(tree: Long): Boolean
    @JvmStatic external fun treeClose(tree: Long)

    /** False for a tree that is past the bounds on what is handed over, which is not laid out. */
    @JvmStatic external fun treeIsWhole(tree: Long): Boolean

    /** The `src`s of the tree's `mglyph`s, each once, in the markup's order. */
    @JvmStatic external fun treeSources(tree: Long): Array<String>?

    /** Shared bounded byte decoding for the SDK XML parser. Only a library with [hasPlatformParser] has it. */
    @JvmStatic external fun decodeMarkup(data: ByteArray): String

    /** Which face of the font file in `buffer` has this PostScript name, or -1. */
    @JvmStatic external fun fontIndexNamed(buffer: ByteBuffer, name: String): Int

    @JvmStatic external fun faceNew(buffer: ByteBuffer, index: Int, tags: IntArray, values: DoubleArray, measurer: Any?): Long

    @JvmStatic external fun faceRelease(face: Long)

    @JvmStatic external fun fontsNew(face: Long, fallback: Any): Long

    @JvmStatic external fun fontsFree(fonts: Long)

    /** The layout as [LayoutBytes] reads it. Throws a [MathLayoutException]. */
    @JvmStatic external fun layout(
        tree: Long, fonts: Long, fontSize: Double, color: Int, isDisplay: Boolean, hasScriptForms: Boolean, deviceScale: Double,
        sources: Array<String>, images: DoubleArray, maximumWidth: Double, firstRowMaximumWidth: Double,
    ): ByteArray

    @JvmStatic external fun catalogNew(
        vocabularies: Array<Any>, languages: Array<String>, words: Array<String>, accentsBefore: IntArray, ordinals: Array<Array<String>>,
    ): Long

    @JvmStatic external fun builtinVocabulary(language: String): Array<String>?
    @JvmStatic external fun builtinCompose(language: String, phrase: Int, parts: Array<String>, number: Long, flag: Boolean): String

    @JvmStatic external fun catalogFree(catalog: Long)

    @JvmStatic external fun languages(catalog: Long): Array<String>?

    /** The reading, then the tag of the vocabulary it is in. */
    @JvmStatic external fun read(tree: Long, locale: String, catalog: Long): Array<String>?

    // What the JNI layer calls. Any thread may, and several at once.

    /** The exception for an `MMLStatus`. */
    @JvmStatic
    fun failure(status: Int, detail: String?): Throwable = when (status) {
        1 -> MathLayoutException.Unsupported(detail ?: "")
        2 -> MathLayoutException.LimitExceeded()
        3 -> MathLayoutException.InvalidMarkup(detail ?: "")
        else -> MathLayoutException.InvalidMarkup("internal error")
    }

    /** The document `data` as UTF-8, from the legacy encoding that its XML declaration names, or null. */
    @JvmStatic
    fun decode(name: String, data: ByteArray): ByteArray? = markupInUtf8(name, data)

    @JvmStatic
    fun faceFor(source: Any, character: Int): Long = (source as FontLibrary).faceFor(character)

    @JvmStatic
    fun faceNamed(source: Any, name: String, isBold: Boolean, isItalic: Boolean): Long = (source as FontLibrary).faceNamed(name, isBold, isItalic)

    @JvmStatic
    fun ink(measurer: Any, glyph: Int): FloatArray? = (measurer as InkMeasurer).ink(glyph)

    @JvmStatic
    fun compose(vocabulary: Any, phrase: Int, parts: Array<String>, number: Long, flag: Boolean): String {
        // The library has the phrases of this package, which `countMismatch` holds it to, so another number is a defect.
        val known = MathPhrase.entries.getOrNull(phrase) ?: throw IllegalArgumentException("No MathPhrase has the number $phrase")
        return (vocabulary as MathVocabulary).compose(known, parts.asList(), number, flag)
    }

    /**
     * Frees what the core made for `owner` once nothing refers to `owner` any more. `free` must not refer
     * to it. Nothing here has a thread: what is owed is freed when the next owner comes.
     */
    fun own(owner: Any, free: () -> Unit) {
        synchronized(owed) {
            while (true) {
                val gone = queue.poll() as Owed? ?: break
                owed.remove(gone)
                gone.free()
            }
            owed.add(Owed(owner, free))
        }
    }

    private class Owed(owner: Any, val free: () -> Unit) : PhantomReference<Any>(owner, queue)

    private val queue = ReferenceQueue<Any>()
    private val owed = HashSet<Owed>()
}
