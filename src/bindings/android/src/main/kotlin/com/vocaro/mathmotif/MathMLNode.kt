package com.vocaro.mathmotif

import java.util.Collections
import java.util.Locale

// Math Motif lays out presentation MathML with an OpenType MATH font and draws it into any
// android.graphics.Canvas. It uses no view, web view or script engine: lay out anywhere, draw anywhere.

/**
 * A MathML element, independent of any XML parser. Token elements (`mi`, `mn`, `mo`,
 * `mtext`, `ms`) carry their character data in [text] and their element children, with their
 * attributes, in [children]; other elements carry their content in [children].
 *
 * An `mglyph` in a token marks its place in [text] with one U+FFFC OBJECT REPLACEMENT CHARACTER, in
 * document order: `<mi>a<mglyph src="s" alt="t"/>b</mi>` is the text "a\uFFFCb" with one `mglyph`
 * child. An embedded `malignmark` records its UTF-16 position in [tokenTextOffset]. A host that builds
 * nodes from its own DOM should do the same. Where it does not, `mglyph` children beyond the markers
 * go after the text, in order, and a marker with no `mglyph` left for it is ignored.
 *
 * The content elements that hold text, `ci`, `cn`, `csymbol`, `cs` and `cbytes`, carry it in
 * [text] too, and each of their children, such as `sep`, records its position there in
 * [tokenTextOffset].
 *
 * A node never changes. It snapshots its attributes and children; later changes to the supplied
 * collections cannot affect the node.
 *
 * @property name Local name in the MathML namespace, such as `mfrac`.
 * @property attributes Attributes by local name.
 * @property tokenTextOffset An embedded `malignmark`'s position in its parent token's raw UTF-16
 * text. Positions are clamped to the text and rounded down inside a surrogate pair. `null` places a
 * marker after the displayed token content, appended `mglyph` children included, before an `ms`
 * token's closing quote.
 */
public class MathMLNode @JvmOverloads constructor(
    public val name: String,
    attributes: Map<String, String> = emptyMap(),
    children: List<MathMLNode> = emptyList(),
    public val text: String = "",
    public val tokenTextOffset: Int? = null,
) {
    public val attributes: Map<String, String> = Collections.unmodifiableMap(LinkedHashMap(attributes))
    public val children: List<MathMLNode> = Collections.unmodifiableList(ArrayList(children))

    /** This element with some of it replaced. */
    public fun copy(
        name: String = this.name,
        attributes: Map<String, String> = this.attributes,
        children: List<MathMLNode> = this.children,
        text: String = this.text,
        tokenTextOffset: Int? = this.tokenTextOffset,
    ): MathMLNode = MathMLNode(name, attributes, children, text, tokenTextOffset)

    /**
     * An English, spoken-style reading of the formula for assistive technologies when the markup has
     * no `alttext`: "x squared plus 1", "start fraction a over b end fraction". Bounded like layout;
     * content past the bounds is left out.
     */
    public val accessibilityDescription: String
        get() = MathSpeech.read(this, "en", MathVocabularyCatalog.standard).text

    /**
     * Reads the formula in the vocabulary for `locale`: a supported variant, then its base language,
     * then English for the entire reading. [MathReading.language] identifies the vocabulary actually
     * used, so a host can select a matching voice. `vocabularies` adds complete vocabularies or
     * regional overrides of a host's; selection happens once before traversal, and missing
     * terminology never inserts another language into the reading.
     *
     * `blanks` has the app's words for blanks, by the `id` of the blank: an `mpadded` with an `id`, a `width`,
     * a `height` and a `depth` around an empty `mi`. A blank without words there, or with empty ones, is read as
     * the vocabulary's [MathWord.BLANK].
     */
    @JvmOverloads
    public fun accessibilityDescription(
        locale: Locale,
        vocabularies: MathVocabularyCatalog = MathVocabularyCatalog.standard,
        blanks: Map<String, String> = emptyMap(),
    ): MathReading = MathSpeech.read(this, locale.toLanguageTag(), vocabularies, blanks)

    /** Compares in a loop, so that a tree thousands of levels deep compares, and skips what both trees share. */
    override fun equals(other: Any?): Boolean {
        if (other !is MathMLNode) return false
        val pending = ArrayList<Pair<MathMLNode, MathMLNode>>()
        pending.add(this to other)
        while (pending.isNotEmpty()) {
            val (a, b) = pending.removeAt(pending.lastIndex)
            if (a === b) continue
            if (a.name != b.name || a.text != b.text || a.tokenTextOffset != b.tokenTextOffset || a.attributes != b.attributes) return false
            if (a.children === b.children) continue
            if (a.children.size != b.children.size) return false
            for (index in a.children.indices) pending.add(a.children[index] to b.children[index])
        }
        return true
    }

    /** Of the element itself and how many children it has: a deep tree hashes as fast as a shallow one. */
    override fun hashCode(): Int = 31 * (31 * (31 * name.hashCode() + text.hashCode()) + attributes.hashCode()) + children.size

    override fun toString(): String = "MathMLNode(name=$name, attributes=$attributes, children=${children.size}, text=$text)"

    public companion object {
        /**
         * Parses a MathML document or fragment (`<math>…</math>`), for callers that have no DOM of
         * their own. Namespaces are resolved and dropped, so a prefixed `<m:math>` reads the same. Only
         * XML's predefined and numeric character references are known. Document type declarations
         * are refused, so no entity can expand and nothing external loads; depth and node count are
         * bounded. An `mglyph` in a token becomes a child and one U+FFFC in the token's text, as
         * [MathMLNode] describes.
         */
        @JvmStatic
        @Throws(MathLayoutException::class)
        public fun parse(xml: ByteArray): MathMLNode = Tree.decode(Native.parse(xml))

        /** Parses UTF-8 LaTeX math using the same layout and speech tree as MathML. */
        @JvmStatic
        @Throws(MathLayoutException::class)
        public fun parseLatex(latex: String): MathMLNode = Tree.decode(Native.parseLatex(latex.toByteArray(Charsets.UTF_8)))
    }
}

/**
 * The engine's bounds on untrusted input. doc/user-guide.md#bounds-and-limitations has the number of each.
 */
public enum class MathLimit {
    /** Levels of elements, one in another. */
    DEPTH,

    /** Elements of the formula. */
    NODES,

    /** Nodes of an XML document, its comments and text included. */
    MARKUP_NODES,

    /** Attributes of one element of an XML document. */
    ELEMENT_ATTRIBUTES,

    /** Attributes of all the elements of an XML document. */
    ATTRIBUTES,

    /** Namespace declarations that the names of an XML document are looked up in. */
    NAMESPACE_WORK,

    /** Elements laid out again to fit nested tables and stretched operators. */
    REPEATED_NODES,

    /** Text of the formula's tokens. */
    TEXT_LENGTH,

    /** Grid positions and cell comparisons of the formula's tables. */
    TABLE_WORK,

    /** Text and parts of rows tried in breaking text into lines. */
    TEXT_WORK,

    /** The formula's width, ascent or descent. */
    EXTENT,

    /** Bytes of markup, or of the text and attributes of a tree that an app builds. */
    MARKUP_BYTES,
}

/**
 * Why a formula was not parsed or laid out. [Unsupported], [LimitExceeded] and [InvalidMarkup] are about
 * the markup. The others are not: the same markup may be laid out once the device's fonts, the package
 * or its build is another, so an app reports them as its own faults and not as the author's.
 */
public sealed class MathLayoutException(message: String) : Exception(message) {
    /** An element the engine does not lay out; callers show `alttext` instead. */
    public class Unsupported(public val element: String) : MathLayoutException("unsupported element: $element")

    /** Deeper, larger or longer than one of the engine's bounds on untrusted input, which [limit] is. */
    public class LimitExceeded(public val limit: MathLimit) : MathLayoutException("limit exceeded: $limit")

    /**
     * Markup that is not MathML the engine can read: an element with the wrong number of children, or
     * XML that does not parse.
     */
    public class InvalidMarkup(public val reason: String) : MathLayoutException("invalid markup: $reason")

    /**
     * No font to lay out with: the engine cannot read the style's font or any math font of the system.
     */
    public class FontUnavailable : MathLayoutException("font unavailable")

    /** A defect in the package. Nothing was laid out, and the package can still be used. */
    public class Internal : MathLayoutException("internal error")

    /** The package was built without the parser for this input, which [format] names: "MathML" or "LaTeX". */
    public class ParserUnavailable(public val format: String) : MathLayoutException("the package was built without the $format parser")
}

/** The core's bounds on untrusted input, as its header has them. */
internal object MathLimits {
    val DEPTH = Native.limitDepth()
    val NODES = Native.limitNodes()
    val MARKUP_BYTES = Native.limitMarkupBytes()
}
