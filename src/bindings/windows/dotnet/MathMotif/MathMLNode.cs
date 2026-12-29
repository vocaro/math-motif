using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Globalization;

namespace MathMotif;

// Math Motif lays out presentation MathML with an OpenType MATH font and draws it with Direct2D,
// into any render target of a host's, or into pixels. It uses no UI framework, web view or script engine.

/// <summary>
/// A MathML element, independent of any XML parser. Token elements (<c>mi</c>,
/// <c>mn</c>, <c>mo</c>, <c>mtext</c>, <c>ms</c>) carry their character data in <see cref="Text"/> and
/// their element children, with their attributes, in <see cref="Children"/>; other elements carry
/// their content in <see cref="Children"/>.
/// </summary>
/// <remarks>
/// An <c>mglyph</c> in a token marks its place in <see cref="Text"/> with one U+FFFC OBJECT
/// REPLACEMENT CHARACTER, in document order: <c>&lt;mi&gt;a&lt;mglyph src="s" alt="t"/&gt;b&lt;/mi&gt;</c>
/// is the text "a￼b" with one <c>mglyph</c> child. An embedded <c>malignmark</c> records its UTF-16
/// position in <see cref="TokenTextOffset"/>. A host that builds nodes from its own DOM should do the
/// same. Where it does not, <c>mglyph</c> children beyond the markers go after the text, in order, and
/// a marker with no <c>mglyph</c> left for it is ignored.
///
/// The content elements that hold text, <c>ci</c>, <c>cn</c>, <c>csymbol</c>, <c>cs</c> and <c>cbytes</c>, carry it in <see
/// cref="Text"/> too, and each of their children, such as <c>sep</c>, records its position there in <see
/// cref="TokenTextOffset"/>.
///
/// A node never changes. The dictionary and child list are snapshotted at construction.
/// </remarks>
public sealed class MathMLNode : IEquatable<MathMLNode>
{
    /// <summary>Local name in the MathML namespace, such as <c>mfrac</c>.</summary>
    public string Name { get; }

    /// <summary>Attributes by local name.</summary>
    public IReadOnlyDictionary<string, string> Attributes { get; }

    public IReadOnlyList<MathMLNode> Children { get; }

    public string Text { get; }

    /// <summary>
    /// An embedded <c>malignmark</c>'s position in its parent token's raw UTF-16 text. Positions are
    /// clamped to the text and rounded down inside a surrogate pair. <c>null</c> places a marker after
    /// the displayed token content, appended <c>mglyph</c> children included, before an <c>ms</c>
    /// token's closing quote.
    /// </summary>
    public int? TokenTextOffset { get; }

    private static readonly IReadOnlyDictionary<string, string> NoAttributes = new ReadOnlyDictionary<string, string>(new Dictionary<string, string>());
    private static readonly IReadOnlyList<MathMLNode> NoChildren = Array.Empty<MathMLNode>();

    public MathMLNode(
        string name,
        IReadOnlyDictionary<string, string>? attributes = null,
        IReadOnlyList<MathMLNode>? children = null,
        string text = "",
        int? tokenTextOffset = null)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(text);
        Name = name;
        Attributes = attributes == null || attributes.Count == 0 ? NoAttributes
            : new ReadOnlyDictionary<string, string>(new Dictionary<string, string>(attributes));
        Children = children == null || children.Count == 0 ? NoChildren : Array.AsReadOnly(children.ToArray());
        Text = text;
        TokenTextOffset = tokenTextOffset;
    }

    /// <summary>This element with some of it replaced. A <c>null</c> keeps what the element has.</summary>
    public MathMLNode Copy(
        string? name = null,
        IReadOnlyDictionary<string, string>? attributes = null,
        IReadOnlyList<MathMLNode>? children = null,
        string? text = null,
        int? tokenTextOffset = null) =>
        new(name ?? Name, attributes ?? Attributes, children ?? Children, text ?? Text, tokenTextOffset ?? TokenTextOffset);

    /// <summary>This element with the token text offset replaced, including by <c>null</c>.</summary>
    public MathMLNode WithTokenTextOffset(int? tokenTextOffset) =>
        new(Name, Attributes, Children, Text, tokenTextOffset);

    /// <summary>
    /// An English, spoken-style reading of the formula for assistive technologies when the markup has
    /// no <c>alttext</c>: "x squared plus 1", "start fraction a over b end fraction". Bounded like
    /// layout; content past the bounds is left out.
    /// </summary>
    public string AccessibilityDescription => MathSpeech.Read(this, "en", MathVocabularyCatalog.Standard).Text;

    /// <summary>
    /// Reads the formula in the vocabulary for <paramref name="locale"/>: a supported variant, then its
    /// base language, then English for the entire reading. <see cref="MathReading.Language"/> identifies
    /// the vocabulary actually used, so a host can select a matching voice. <paramref name="vocabularies"/>
    /// adds complete vocabularies or regional overrides of a host's; selection happens once before
    /// traversal, and missing terminology never inserts another language into the reading.
    /// </summary>
    /// <param name="locale">The culture to read for.</param>
    /// <param name="vocabularies">The vocabularies to choose from, or <c>null</c> for the built-in ones.</param>
    /// <param name="blanks">
    /// The app's words for blanks, by the <c>id</c> of the blank: an <c>mpadded</c> with an <c>id</c>, a <c>width</c>,
    /// a <c>height</c> and a <c>depth</c> around an empty <c>mi</c>. A blank without words there, or with empty ones,
    /// is read as the vocabulary's <see cref="MathWord.Blank"/>.
    /// </param>
    public MathReading GetAccessibilityDescription(CultureInfo locale, MathVocabularyCatalog? vocabularies = null, IReadOnlyDictionary<string, string>? blanks = null)
    {
        ArgumentNullException.ThrowIfNull(locale);
        return MathSpeech.Read(this, locale.Name, vocabularies ?? MathVocabularyCatalog.Standard, blanks);
    }

    /// <summary>
    /// As the overload with a culture, for a BCP 47 tag, which a host's own vocabulary may have though
    /// the system knows no such culture.
    /// </summary>
    public MathReading GetAccessibilityDescription(string localeTag, MathVocabularyCatalog? vocabularies = null, IReadOnlyDictionary<string, string>? blanks = null)
    {
        ArgumentNullException.ThrowIfNull(localeTag);
        return MathSpeech.Read(this, localeTag, vocabularies ?? MathVocabularyCatalog.Standard, blanks);
    }

    public bool Equals(MathMLNode? other) => other is not null && Same(this, other);

    public override bool Equals(object? other) => other is MathMLNode node && Same(this, node);

    /// <summary>Of the element itself and how many children it has: a deep tree hashes as fast as a shallow one.</summary>
    public override int GetHashCode()
    {
        // Attributes are the same in any order.
        int attributes = 0;
        foreach (KeyValuePair<string, string> pair in Attributes) attributes += HashCode.Combine(pair.Key, pair.Value);
        return HashCode.Combine(Name, Text, attributes, Children.Count);
    }

    public override string ToString() => $"MathMLNode(Name={Name}, Attributes={Attributes.Count}, Children={Children.Count}, Text={Text})";

    /// <summary>Compares in a loop, so that a tree thousands of levels deep compares, and skips what both trees share.</summary>
    private static bool Same(MathMLNode first, MathMLNode second)
    {
        var pending = new Stack<(MathMLNode, MathMLNode)>();
        pending.Push((first, second));
        while (pending.Count > 0)
        {
            (MathMLNode a, MathMLNode b) = pending.Pop();
            if (ReferenceEquals(a, b)) continue;
            if (a.Name != b.Name || a.Text != b.Text || a.TokenTextOffset != b.TokenTextOffset || !SameAttributes(a.Attributes, b.Attributes)) return false;
            if (ReferenceEquals(a.Children, b.Children)) continue;
            if (a.Children.Count != b.Children.Count) return false;
            for (int index = 0; index < a.Children.Count; index++) pending.Push((a.Children[index], b.Children[index]));
        }
        return true;
    }

    private static bool SameAttributes(IReadOnlyDictionary<string, string> a, IReadOnlyDictionary<string, string> b)
    {
        if (ReferenceEquals(a, b)) return true;
        if (a.Count != b.Count) return false;
        foreach (KeyValuePair<string, string> pair in a)
        {
            if (!b.TryGetValue(pair.Key, out string? value) || value != pair.Value) return false;
        }
        return true;
    }

    /// <summary>
    /// Parses a MathML document or fragment (<c>&lt;math&gt;…&lt;/math&gt;</c>), for callers that have no
    /// DOM of their own: UTF-8, UTF-16, or in the encoding that its XML declaration names. Namespaces
    /// are resolved and dropped, so a prefixed <c>&lt;m:math&gt;</c> reads the same. Only XML's
    /// predefined and numeric character references are known. Document type declarations are
    /// refused, so no entity can expand and nothing external loads; depth and node count are bounded.
    /// An <c>mglyph</c> in a token becomes a child and one U+FFFC in the token's text, as
    /// <see cref="MathMLNode"/> describes.
    /// </summary>
    /// <exception cref="MathLayoutException">The markup is not MathML that can be read.</exception>
    public static MathMLNode Parse(ReadOnlySpan<byte> xml) => ParseInput(xml, false);

    /// <summary>Parses LaTeX math using the shared layout and speech tree.</summary>
    public static MathMLNode ParseLatex(string latex) => ParseInput(System.Text.Encoding.UTF8.GetBytes(latex), true);

    private static unsafe MathMLNode ParseInput(ReadOnlySpan<byte> xml, bool latex)
    {
        MMLNode* node = null;
        MMLText* detail = null;
        MMLStatus status;
        // A pointer that is never NULL, though there are no bytes.
        byte none = 0;
        fixed (byte* data = xml)
        {
            byte* start = data == null ? &none : data;
            status = latex ? Native.mml_node_parse_latex(start, (nuint)xml.Length, &node, &detail)
                : Native.mmlw_node_parse(start, (nuint)xml.Length, &node, &detail);
        }
        if (node == null) throw Native.Failure(status, detail);
        try
        {
            Native.mml_text_free(detail);
            return Tree.Decode(node);
        }
        finally
        {
            Native.mml_node_free(node);
        }
    }
}

/// <summary>
/// The engine's bounds on untrusted input. doc/user-guide.md#bounds-and-limitations has the number of each.
/// </summary>
public enum MathLimit
{
    /// <summary>Levels of elements, one in another.</summary>
    Depth,

    /// <summary>Elements of the formula.</summary>
    Nodes,

    /// <summary>Nodes of an XML document, its comments and text included.</summary>
    MarkupNodes,

    /// <summary>Attributes of one element of an XML document.</summary>
    ElementAttributes,

    /// <summary>Attributes of all the elements of an XML document.</summary>
    Attributes,

    /// <summary>Namespace declarations that the names of an XML document are looked up in.</summary>
    NamespaceWork,

    /// <summary>Elements laid out again to fit nested tables and stretched operators.</summary>
    RepeatedNodes,

    /// <summary>Text of the formula's tokens.</summary>
    TextLength,

    /// <summary>Grid positions and cell comparisons of the formula's tables.</summary>
    TableWork,

    /// <summary>Text and parts of rows tried in breaking text into lines.</summary>
    TextWork,

    /// <summary>The formula's width, ascent or descent.</summary>
    Extent,

    /// <summary>Bytes of markup, or of the text and attributes of a tree that an app builds.</summary>
    MarkupBytes,
}

/// <summary>
/// Why a formula was not parsed or laid out. <see cref="Unsupported"/>, <see cref="LimitExceeded"/> and
/// <see cref="InvalidMarkup"/> are about the markup. The others are not: the same markup may be laid out
/// once the installation, the library or its build is another, so an app reports them as its own faults
/// and not as the author's.
/// </summary>
public abstract class MathLayoutException : Exception
{
    private MathLayoutException(string message) : base(message)
    {
    }

    /// <summary>An element the engine does not lay out; callers show <c>alttext</c> instead.</summary>
    public sealed class Unsupported : MathLayoutException
    {
        public Unsupported(string element) : base($"unsupported element: {element}") => Element = element;

        public string Element { get; }
    }

    /// <summary>Deeper, larger or longer than one of the engine's bounds on untrusted input.</summary>
    public sealed class LimitExceeded : MathLayoutException
    {
        public LimitExceeded(MathLimit limit) : base($"limit exceeded: {limit}") => Limit = limit;

        /// <summary>The bound that the formula is past.</summary>
        public MathLimit Limit { get; }
    }

    /// <summary>
    /// Markup that is not MathML the engine can read: an element with the wrong number of children, or
    /// XML that does not parse.
    /// </summary>
    public sealed class InvalidMarkup : MathLayoutException
    {
        public InvalidMarkup(string reason) : base($"invalid markup: {reason}") => Reason = reason;

        public string Reason { get; }
    }

    /// <summary>
    /// No font to lay out with: the style's font file cannot be read, is no font that the core reads, or
    /// has no face at the style's index, or Windows has no font for the style.
    /// </summary>
    public sealed class FontUnavailable : MathLayoutException
    {
        public FontUnavailable() : base("font unavailable")
        {
        }
    }

    /// <summary>A defect in the library. Nothing was laid out, and the library can still be used.</summary>
    public sealed class Internal : MathLayoutException
    {
        public Internal() : base("internal error")
        {
        }
    }

    /// <summary>The library was built without the parser for this input.</summary>
    public sealed class ParserUnavailable : MathLayoutException
    {
        public ParserUnavailable(string format) : base($"the library was built without the {format} parser") => Format = format;

        /// <summary>The input that is not parsed: "MathML" or "LaTeX".</summary>
        public string Format { get; }
    }
}
