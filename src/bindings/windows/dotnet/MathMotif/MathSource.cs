using System;
using System.Runtime.InteropServices;
using System.Text;

namespace MathMotif;

/// <summary>The core's record of where a tree is in its markup, freed with this.</summary>
internal sealed unsafe class SourceHandle : SafeHandle
{
    public SourceHandle(MMLSource* source) : base(IntPtr.Zero, true) => SetHandle((IntPtr)source);

    public override bool IsInvalid => handle == IntPtr.Zero;

    public MMLSource* Pointer => (MMLSource*)handle;

    protected override bool ReleaseHandle()
    {
        Native.mml_source_free((MMLSource*)handle);
        return true;
    }
}

/// <summary>
/// A formula parsed from its markup, with where in the markup each element and each character of its text is.
/// </summary>
/// <remarks>
/// <see cref="MathLayout"/> lays out <see cref="Node"/>. With <see cref="MathStyle.Links"/>, the layout names an
/// element by its place in document order, and a source has the markup of that element.
///
/// Places are in UTF-16 units from the start of the markup, as <see cref="string"/> has them. A document that is
/// parsed from bytes has them in its decoded text, without a byte order mark. Any thread may use a source.
/// Dispose it to free the core's memory at once, and else the garbage collector does.
/// </remarks>
public sealed unsafe class MathSource : IDisposable
{
    private readonly SourceHandle source;

    /// <summary>The formula. It remains valid after disposal.</summary>
    public MathMLNode Node { get; }

    private MathSource(MathMLNode node, SourceHandle source)
    {
        Node = node;
        this.source = source;
    }

    /// <summary>Parses a MathML document or fragment, as <see cref="MathMLNode.Parse"/> does.</summary>
    /// <exception cref="MathSourceException">The markup is not MathML that can be read.</exception>
    public static MathSource Parse(ReadOnlySpan<byte> xml) => ParseInput(xml, false);

    /// <summary>Parses LaTeX math, as <see cref="MathMLNode.ParseLatex"/> does.</summary>
    /// <exception cref="MathSourceException">The expression is not LaTeX that can be read.</exception>
    public static MathSource ParseLatex(string latex)
    {
        ArgumentNullException.ThrowIfNull(latex);
        return ParseInput(Encoding.UTF8.GetBytes(latex), true);
    }

    private static MathSource ParseInput(ReadOnlySpan<byte> markup, bool latex)
    {
        MMLNode* node = null;
        MMLSource* source = null;
        MMLText* detail = null;
        long offset = -1;
        MMLStatus status;
        // A pointer that is never NULL, though there are no bytes.
        byte none = 0;
        fixed (byte* data = markup)
        {
            byte* start = data == null ? &none : data;
            nuint length = (nuint)markup.Length;
            status = latex ? Native.mml_node_parse_latex_with_source(start, length, 1, &node, &source, &offset, &detail)
                : OperatingSystem.IsWindows()
                ? Native.mmlw_node_parse_with_source(start, length, 1, &node, &source, &offset, &detail)
                : Native.mml_node_parse_with_source(start, length, null, null, 1, &node, &source, &offset, &detail);
        }
        var handle = new SourceHandle(source);
        try
        {
            if (node == null) throw new MathSourceException(Native.Failure(status, detail), offset >= 0 ? checked((int)offset) : null);
            Native.mml_text_free(detail);
            return new MathSource(Tree.Decode(node), handle);
        }
        catch
        {
            handle.Dispose();
            throw;
        }
        finally
        {
            Native.mml_node_free(node);
        }
    }

    /// <summary>
    /// The markup of the element at <paramref name="index"/> in document order, where the root is 0: in MathML
    /// from its start tag through its end tag, and in LaTeX what the element was made from. For an element that
    /// the parser adds and nothing is written for, it is empty and at the place where the element belongs.
    /// <c>null</c> when there is no such element.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The source is disposed.</exception>
    public Range? ElementRange(int index)
    {
        if (index < 0) return null;
        bool isHeld = false;
        source.DangerousAddRef(ref isHeld);
        try
        {
            MMLRange range;
            return Native.mml_source_element(source.Pointer, (nuint)index, &range) != 0 ? Read(range) : null;
        }
        finally
        {
            source.DangerousRelease();
        }
    }

    /// <summary>
    /// The markup of a part of the text of the element at <paramref name="index"/>, such as
    /// <see cref="MathLayout.Link.Text"/>. A character that an entity, a character reference or a LaTeX command
    /// stands for has all of it. <c>null</c> for an element without text, and when there is no such element.
    /// </summary>
    /// <exception cref="ArgumentException"><paramref name="text"/> counts from the end.</exception>
    /// <exception cref="ObjectDisposedException">The source is disposed.</exception>
    public Range? TextRange(int index, Range text)
    {
        if (text.Start.IsFromEnd || text.End.IsFromEnd) throw new ArgumentException("A range from the start of the text.", nameof(text));
        if (index < 0) return null;
        bool isHeld = false;
        source.DangerousAddRef(ref isHeld);
        try
        {
            MMLRange range;
            return Native.mml_source_text(source.Pointer, (nuint)index, (nuint)text.Start.Value, (nuint)text.End.Value, &range) != 0 ? Read(range) : null;
        }
        finally
        {
            source.DangerousRelease();
        }
    }

    private static Range Read(MMLRange range) => checked((int)range.Start..(int)range.End);

    public void Dispose() => source.Dispose();
}

/// <summary>Why markup was not parsed, and where: what <see cref="MathSource"/> throws.</summary>
public sealed class MathSourceException : Exception
{
    internal MathSourceException(MathLayoutException error, int? offset) : base(error.Message, error)
    {
        Error = error;
        Offset = offset;
    }

    /// <summary>Why, as <see cref="MathMLNode.Parse"/> throws it.</summary>
    public MathLayoutException Error { get; }

    /// <summary>
    /// The place in the markup of what is at fault, in UTF-16 units as <see cref="MathSource"/> has them;
    /// <c>null</c> where the parser knows none, as for an encoding that it cannot read.
    /// </summary>
    public int? Offset { get; }
}
