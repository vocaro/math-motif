package com.vocaro.mathmotif

import java.io.Closeable
import java.lang.ref.Reference
import java.util.Collections

/**
 * A spoken reading of a formula and the language it is written in.
 *
 * @property language Actual selected BCP 47 vocabulary tag, including a supported region, script or
 * variant. Unsupported locales use the base language or a whole-reading English fallback ("en").
 * Literal author text may use a different language; it is never translated.
 * @property exceededLimit The bound on untrusted input that the formula is past, the first that was met,
 * when the reading leaves out some of it. `null` for a reading of the whole formula.
 */
public data class MathReading @JvmOverloads constructor(val text: String, val language: String, val exceededLimit: MathLimit? = null) {
    public companion object {
        /** The built-in base languages, as BCP 47 tags. See [supportedLocales] for variants. */
        @JvmStatic
        public val languages: List<String> = Collections.unmodifiableList(listOf("en", "fr", "de", "es", "it"))

        /** All built-in language and variant tags. */
        @JvmStatic
        public val supportedLocales: List<String>
            get() = MathVocabularyCatalog.standard.languages
    }
}

/** The four corners of an `mmultiscripts` base, independent of reading order. */
public enum class MathScriptPosition { RIGHT_SUBSCRIPT, RIGHT_SUPERSCRIPT, LEFT_SUBSCRIPT, LEFT_SUPERSCRIPT }

/**
 * The phrases a vocabulary composes: the parts that each is given, already read, then what `number`
 * and `flag` are. They are zero and false for the others. A part is empty where the formula leaves it
 * out or the bounds do.
 */
public enum class MathPhrase {
    /** Any number of parts to join, such as a row's. Leave empty ones out. */
    JOIN,

    /** The accent's word and its base. `flag`: the word goes before the base. */
    ACCENT,

    /** `number`: the column, which may be negative. */
    COLUMN,

    /** The alignment's word. `number`: which it is, from 0 for [MathWord.ALIGNMENT_LEFT]. */
    ALIGNMENT,

    /** The radicand and the index's ordinal. */
    ORDINAL_ROOT,

    /** The numerator and the denominator. `flag`: both are single tokens. */
    FRACTION,
    SQUARED,
    CUBED,

    /** The base. `number`: how many primes. */
    PRIMED,

    /** The base and the exponent. `flag`: the exponent is a single token. */
    POWER,

    /** The base and the script. */
    SUBSCRIPTED,

    /** The radicand. `flag`: it is more than a single token, so say where it ends. */
    SQUARE_ROOT,
    CUBE_ROOT,

    /** The radicand and the index. */
    ROOT,

    /** The base and the script. */
    UNDER,
    OVER,

    /** The base, the lower limit and the upper limit. */
    LIMITS,

    /** The script. `number`: a [MathScriptPosition], by its place among them. `flag`: it is a single token. */
    SCRIPT,

    /** `number`: how many rows. */
    TABLE,

    /** `number`: which row of a table or stack, from 1. */
    ROW,

    /** `number`: how many rows of digits. */
    STACK,

    /** The carries or borrows over a row, joined. */
    CARRIES,

    /** The carry. */
    CROSSED_OUT,

    /** `number`: how many rows of working. */
    LONG_DIVISION,
    DIVISOR,
    DIVIDEND,
    RESULT,

    // A vocabulary need not have those from here on. Where it returns an empty text for one, the reading says it
    // in the vocabulary's other phrases.

    /** `number`: which line of several equations, from 1. If empty, [ROW] is read. */
    EQUATION_LINE,

    /** The label of an equation, without the parentheses around it. If empty, the label alone is read. */
    LABEL,

    /**
     * The upper and the lower part of a binomial coefficient. `flag`: both are single tokens, and nothing follows
     * that could be heard as part of them. If empty, a [FRACTION] in parentheses is read.
     */
    BINOMIAL,

    /** The upper and the lower part of a stack without a line or parentheses. `flag`: as for [BINOMIAL]. If empty, a [FRACTION] is read. */
    ABOVE,

    /**
     * What is struck out. `flag`: it is a single token, and nothing follows that could be heard as part of it. If
     * empty, the content alone is read.
     */
    STRUCK,

    /** What has a box around it. `flag`: as for [STRUCK]. If empty, the content alone is read. */
    BOXED,

    /**
     * The cases of a definition by cases, joined, each after its [CASE_LINE], without the brace before them.
     * `number`: how many. `flag`: nothing follows them in the formula. If empty, a [TABLE] after the brace is read.
     */
    CASES,

    /** `number`: which case, from 1. If empty, [ROW] is read. */
    CASE_LINE,

    /** Two or more conditions under an operator, with a comma between each. If empty, the conditions alone are read. */
    CONDITIONS,

    /** A base of more than one part that a brace, or what is over or under it, belongs to. If empty, the base alone is read. */
    QUANTITY,

    /** The base and the script over it, which is neither a limit nor an accent. If empty, [OVER] is read. */
    WITH_ABOVE,

    /** The base and the script under it, likewise. If empty, [UNDER] is read. */
    WITH_BELOW,
}

/** The words a vocabulary has one by one. */
public enum class MathWord {
    // The symbols.
    PLUS, MINUS, PLUS_OR_MINUS, MINUS_OR_PLUS, TIMES, DIVIDED_BY, SLASH, EQUALS, NOT_EQUAL, LESS,
    GREATER, LESS_OR_EQUAL, GREATER_OR_EQUAL, APPROXIMATELY, EQUIVALENT, SIMILAR, PROPORTIONAL,
    RIGHT_ARROW, LEFT_ARROW, IMPLIES, IF_AND_ONLY_IF, ELEMENT, NOT_ELEMENT, SUBSET, SUBSET_OR_EQUAL,
    UNION, INTERSECTION, SUM, PRODUCT, INTEGRAL, CONTOUR_INTEGRAL, PARTIAL, NABLA, SQUARE_ROOT, PRIME,
    DOUBLE_PRIME, FACTORIAL, PERCENT, DEGREES, INFINITY, OPEN_PAREN, CLOSE_PAREN, OPEN_BRACKET,
    CLOSE_BRACKET, OPEN_BRACE, CLOSE_BRACE, VERTICAL_BAR, DOUBLE_VERTICAL_BAR, OPEN_ANGLE, CLOSE_ANGLE,
    ELLIPSIS, FOR_ALL, EXISTS, NOT, AND, OR,

    // Accents, over or under a base.
    ACCENT_HAT, ACCENT_TILDE, ACCENT_BAR, ACCENT_UNDERBAR, ACCENT_DOT, ACCENT_DOUBLE_DOT, ACCENT_VECTOR,
    ACCENT_CHECK, ACCENT_BREVE, ACCENT_OVERBRACE, ACCENT_UNDERBRACE,

    // Zero to nine.
    DIGIT0, DIGIT1, DIGIT2, DIGIT3, DIGIT4, DIGIT5, DIGIT6, DIGIT7, DIGIT8, DIGIT9,

    // The characters of a number.
    POINT, COMMA, SPACE, COLON, SEMICOLON,

    // Elementary math: introductions to a column and to the alignment, an `msline` as wide as its stack, and a row of carries.
    COLUMN, ALIGNMENT, FULL_WIDTH, CARRIES_OR_BORROWS,

    // The alignments of a stack.
    ALIGNMENT_LEFT, ALIGNMENT_CENTER, ALIGNMENT_RIGHT, ALIGNMENT_DECIMAL_POINT,

    // Where a carry stands.
    LOCATION_WEST, LOCATION_NORTH_WEST, LOCATION_NORTH, LOCATION_NORTH_EAST, LOCATION_EAST,
    LOCATION_SOUTH_EAST, LOCATION_SOUTH, LOCATION_SOUTH_WEST,

    // How a carry strikes out its digit.
    STRIKE_UPWARD_DIAGONAL, STRIKE_DOWNWARD_DIAGONAL, STRIKE_VERTICAL, STRIKE_HORIZONTAL,

    // The notations of a long division, by `longdivstyle`.
    FRAME_LEFT_TOP, FRAME_STACKED_RIGHT_RIGHT, FRAME_MEDIUM_STACKED_RIGHT_RIGHT,
    FRAME_SHORT_STACKED_RIGHT_RIGHT, FRAME_RIGHT_TOP, FRAME_LEFT_SLASH_RIGHT, FRAME_LEFT_PAREN_RIGHT,
    FRAME_COLON_RIGHT_EQUALS_RIGHT, FRAME_STACKED_LEFT_LEFT, FRAME_STACKED_LEFT_LINE_TOP,

    // The end of a stack, an `msline`, a column or row with nothing in it, and the end of a long division.
    END_STACK, LINE, BLANK, END_LONG_DIVISION,

    // More symbols. A vocabulary may leave out any of these: the symbol is then read as it is written.
    PARALLEL, PERPENDICULAR, BOTTOM, TOP, CONGRUENT, ASYMPTOTICALLY_EQUAL, MUCH_LESS, MUCH_GREATER,
    MAPS_TO, LEFT_RIGHT_ARROW, UP_ARROW, DOWN_ARROW, EMPTY_SET, SET_MINUS, SUPERSET,
    SUPERSET_OR_EQUAL, PROPER_SUBSET, CIRCLED_PLUS, CIRCLED_TIMES, COMPOSED, BIG_UNION,
    BIG_INTERSECTION, DIRECT_SUM, COPRODUCT, DOUBLE_INTEGRAL, TRIPLE_INTEGRAL, H_BAR, SCRIPT_L,
    REAL_PART, IMAGINARY_PART, ALEPH, ANGLE, LEFT_FLOOR, RIGHT_FLOOR, LEFT_CEILING, RIGHT_CEILING,
    PROVES, MODELS, THEREFORE, BECAUSE, DAGGER, PRECEDES, SUCCEEDS, VERTICAL_ELLIPSIS,
    DIAGONAL_ELLIPSIS,

    /** What "!" is over, under or beside a base, where it is no [FACTORIAL]. */
    EXCLAMATION_MARK,

    // More accents, over a base. A vocabulary may leave out any of these: the accent is then read as any other
    // script over the base is.
    ACCENT_ACUTE, ACCENT_GRAVE, ACCENT_RING, ACCENT_LEFT_ARROW, ACCENT_LEFT_RIGHT_ARROW,
}

/** The accents in the order of their bits in the C interface. */
private val ACCENTS: List<MathWord> = MathWord.entries.let {
    it.subList(MathWord.ACCENT_HAT.ordinal, MathWord.ACCENT_UNDERBRACE.ordinal + 1) +
        it.subList(MathWord.ACCENT_ACUTE.ordinal, MathWord.ACCENT_LEFT_RIGHT_ARROW.ordinal + 1)
}

/**
 * One language's way of reading a formula aloud. The speaker walks the tree and hands each
 * construct's spoken parts to [compose], so every language puts its own words in its own order: "x
 * squared" is "x au carré", "x vector" is "vecteur x". Nothing here is optional but the words
 * that [MathWord] says may be left out: a language that lacked another would otherwise borrow one in the
 * middle of a reading. doc/user-guide.md#custom-vocabularies says what a vocabulary must supply.
 */
public interface MathVocabulary {
    /** BCP 47 tag of the language: a language, and perhaps a script, a region and variants. */
    public val language: String

    /**
     * Every [MathWord]. A vocabulary with one missing or empty is left out of a catalog, except for those from
     * [MathWord.PARALLEL] on: a symbol or accent of these without a word is read as it is written.
     */
    public val words: Map<MathWord, String>

    /** The accents, of the words that begin with `ACCENT_`, that are said before their base. */
    public val accentsBefore: Set<MathWord>
        get() = emptySet()

    /**
     * Ordinals for the roots of indices: "4" to "fourth". An index without one is read by
     * [MathPhrase.ROOT]. A vocabulary with an empty ordinal is left out of a catalog.
     */
    public val ordinalRoots: Map<String, String>
        get() = emptyMap()

    /**
     * Composes a phrase of parts that are already read, as long in proportion as they are. It must not
     * read the formula again or translate author text. Several threads may call it at once.
     *
     * It is called before the reading returns, on the thread that reads or, for a deep formula on a thread
     * with little stack left, on a thread of the package's while that one waits. So it must not wait for a
     * lock that the reading thread holds, nor for another thread that parses, lays out or reads, and it
     * finds no thread-local value of the reading thread's.
     *
     * An exception that it throws ends the reading, which throws it to its caller. No other phrase of
     * that reading is composed.
     */
    public fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String
}

/** Inherits complete vocabulary and composition rules from an explicit base. */
public open class MathRegionalVocabulary(
    final override val language: String,
    private val base: MathVocabulary,
    words: Map<MathWord, String> = emptyMap(),
    accentsBefore: Set<MathWord> = base.accentsBefore,
    ordinalRoots: Map<String, String> = base.ordinalRoots,
) : MathVocabulary {
    override val words: Map<MathWord, String> = Collections.unmodifiableMap(base.words + words)
    override val accentsBefore: Set<MathWord> = Collections.unmodifiableSet(accentsBefore.toSet())
    override val ordinalRoots: Map<String, String> = Collections.unmodifiableMap(ordinalRoots.toMap())

    override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String =
        base.compose(phrase, parts, number, flag)
}

/** A complete built-in vocabulary, selected by its exact supported tag. */
public class MathBuiltInVocabulary(override val language: String) : MathVocabulary {
    private val data = requireNotNull(Native.builtinVocabulary(language)) { "Unknown built-in vocabulary: $language" }
    override val words: Map<MathWord, String> = Collections.unmodifiableMap(MathWord.entries.associateWith { data[it.ordinal] })
    override val accentsBefore: Set<MathWord> = Collections.unmodifiableSet(ACCENTS
        .filterIndexed { bit, _ -> data[MathWord.entries.size].toInt() and (1 shl bit) != 0 }.toSet())
    override val ordinalRoots: Map<String, String> = Collections.unmodifiableMap(
        data.drop(MathWord.entries.size + 1).chunked(2).associate { it[0] to it[1] },
    )
    override fun compose(phrase: MathPhrase, parts: List<String>, number: Long, flag: Boolean): String =
        Native.builtinCompose(language, phrase.ordinal, parts.toTypedArray(), number, flag)
}

/** The core's catalog at `pointer`, and how many readings are using it. */
internal class CatalogHandle(private val pointer: Long) {
    private var readings = 0
    private var isClosed = false

    /** Calls `body` with the core's catalog, which is not freed before it returns. */
    fun <Result> read(body: (Long) -> Result): Result {
        synchronized(this) {
            check(!isClosed) { "The vocabulary catalog is closed" }
            readings++
        }
        try {
            return body(pointer)
        } finally {
            val isLast = synchronized(this) { --readings == 0 && isClosed }
            if (isLast) Native.catalogFree(pointer)
        }
    }

    /** Frees the core's catalog, now or once the last reading that uses it returns. Called once. */
    fun close() {
        val isUnused = synchronized(this) {
            isClosed = true
            readings == 0
        }
        if (isUnused) Native.catalogFree(pointer)
    }
}

/**
 * Immutable, per-call vocabulary selection. Custom entries precede the built-ins; the first complete
 * entry for a canonical tag wins. There is no mutable process-wide registration. Vocabularies are
 * trusted code: keep generated output bounded by the spoken operands.
 *
 * Invalid tags and incomplete vocabularies are ignored, allowing selection to fall back before the
 * tree is read. Tags support language, optional script and region, and BCP 47 variants. Extensions
 * are voice preferences, not independent vocabularies; they are stripped from requested locales.
 *
 * A catalog with vocabularies of a host's owns native memory. [close] frees it at once. Without that,
 * it is freed soon after the garbage collector finds the catalog unused, so closing one is optional.
 */
public class MathVocabularyCatalog(vocabularies: List<MathVocabulary>) : Closeable {
    /** Kept for the core's catalog, which has only weak references to them. */
    private val held: Array<Any> = vocabularies.toTypedArray()

    /** `null` for the built-in vocabularies alone, which own nothing. */
    private val handle: CatalogHandle?
    private val owned: Owned?

    /** Actual voice tags of the selectable complete vocabularies, in registration order. */
    public val languages: List<String>

    init {
        val all = MathWord.entries
        val accents = ACCENTS
        val pointer = if (vocabularies.isEmpty()) 0 else Native.catalogNew(
            held,
            Array(vocabularies.size) { vocabularies[it].language },
            Array(vocabularies.size * all.size) { vocabularies[it / all.size].words[all[it % all.size]] ?: "" },
            IntArray(vocabularies.size) { index ->
                // Bit 0 for the first accent, bit 1 for the next.
                accents.foldIndexed(0) { bit, bits, accent -> if (accent in vocabularies[index].accentsBefore) bits or (1 shl bit) else bits }
            },
            Array(vocabularies.size) { index -> vocabularies[index].ordinalRoots.flatMap { listOf(it.key, it.value) }.toTypedArray() },
        )
        val made = if (pointer == 0L) null else CatalogHandle(pointer)
        handle = made
        owned = made?.let { Owned.by(this) { it.close() } }
        languages = Collections.unmodifiableList(Native.languages(pointer)?.asList() ?: emptyList())
    }

    /** Calls `body` with the core's catalog, or zero for the built-in vocabularies alone. */
    internal fun <Result> read(body: (Long) -> Result): Result {
        try {
            return if (handle == null) body(0) else handle.read(body)
        } finally {
            // The core's catalog and the vocabularies are in use until here.
            Reference.reachabilityFence(held)
            Reference.reachabilityFence(this)
        }
    }

    /**
     * Frees the native memory now, or once the readings that are using the catalog have returned. A
     * reading that begins later throws an [IllegalStateException]. [languages] stays. Closing a catalog
     * again does nothing, nor does closing one of the built-in vocabularies alone, such as [standard],
     * which can still be read with.
     */
    override fun close() {
        owned?.free()
    }

    public companion object {
        /** The built-in vocabularies alone. */
        @JvmStatic
        public val standard: MathVocabularyCatalog = MathVocabularyCatalog(emptyList())
    }
}

internal object MathSpeech {
    fun read(node: MathMLNode, locale: String, vocabularies: MathVocabularyCatalog, blanks: Map<String, String> = emptyMap()): MathReading {
        val words = blanks.flatMap { (id, words) -> listOf(id, words) }.toTypedArray()
        val reading = vocabularies.read { catalog -> Tree.handed(node) { Native.read(it, locale, catalog, words) } }
        return if (reading == null) MathReading("", "en") else MathReading(reading[0], reading[1], Native.limit(reading[2]))
    }
}
