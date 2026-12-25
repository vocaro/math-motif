using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace MathMotif;

/// <summary>
/// A tree as it crosses to the core and back. Both directions walk it without recursing, for a tree
/// deeper than the calling thread has stack for.
/// </summary>
/// <remarks>
/// Encoded, it is the core's own <c>MMLNode</c>, which this owns.
/// </remarks>
internal sealed unsafe class Tree : IDisposable
{
    private MMLNode* root;

    /// <summary>The <c>src</c>s of its <c>mglyph</c>s, each once, in the markup's order.</summary>
    public IReadOnlyList<string> Sources { get; }

    /// <summary>Whether all of it that matters is here: false when it is past the bounds on what is handed over.</summary>
    public bool IsWhole { get; }

    public MMLNode* Root => root;

    private Tree(MMLNode* root, IReadOnlyList<string> sources, bool isWhole)
    {
        this.root = root;
        Sources = sources;
        IsWhole = isWhole;
    }

    public void Dispose()
    {
        Native.mml_node_free(root);
        root = null;
    }

    /// <summary>
    /// How deep a tree is handed over. The core refuses to lay out, and leaves out of a reading, what
    /// is deeper than this, so a host's deeper tree costs no more.
    /// </summary>
    private const int Depth = MathLimits.Depth + 2;

    /// <summary>Elements that draw nothing and say nothing, whatever they hold.</summary>
    private static readonly HashSet<string> Silent = new() { "none", "mprescripts", "annotation", "annotation-xml" };

    private static readonly HashSet<string> Annotations = new() { "annotation", "annotation-xml" };

    /// <summary>An annotation that the core draws and reads where a <c>semantics</c> has Content MathML.</summary>
    private static bool IsPresentation(MathMLNode node) =>
        node.Name == "annotation-xml" && node.Children.Count > 0 && node.Attributes.TryGetValue("encoding", out string? encoding)
        && encoding.Trim().ToLowerInvariant() is "mathml-presentation" or "application/mathml-presentation+xml";

    private static bool IsSilent(MathMLNode node) => Silent.Contains(node.Name) && !IsPresentation(node);

    private struct Frame
    {
        public MathMLNode Source;
        public int Next;

        /// <summary>Whether a child that is no annotation was handed over.</summary>
        public bool HasShown;
    }

    /// <summary>
    /// Hands <paramref name="source"/> over. In a tree that a host builds, one list of children may be
    /// under many parents: it is in memory once, but the core has each element apart. So this stops, in
    /// document order, past several times the elements that the core lays out or reads, and past as much
    /// text as the parser accepts.
    /// </summary>
    public static Tree Encode(MathMLNode source)
    {
        var names = new Scratch();
        var values = new Scratch();
        var sources = new List<string>();
        var seen = new HashSet<string>();
        // The elements that are not yet a child of one: the core frees what is under them.
        var open = new List<IntPtr>();
        var frames = new List<Frame>();
        int count = 1;
        long size = 0;
        int passed = 0;

        // `text` is the token's that the element is in.
        void Open(MathMLNode element, string text)
        {
            if (element.Name == "mglyph" && element.Attributes.TryGetValue("src", out string? src) && src.Length > 0 && seen.Add(src)) sources.Add(src);
            MMLNode* node = Native.mml_node_new(names.Encode(element.Name));
            if (node == null) throw new MathLayoutException.InvalidMarkup("internal error");
            open.Add((IntPtr)node);
            if (IsSilent(element)) return;
            foreach (KeyValuePair<string, string> attribute in element.Attributes)
            {
                MMLString name = names.Encode(attribute.Key);
                MMLString value = values.Encode(attribute.Value);
                size += (long)name.Length + (long)value.Length;
                Native.mml_node_set_attribute(node, name, value);
            }
            MMLString content = names.Encode(element.Text);
            size += (long)content.Length;
            if (content.Length > 0) Native.mml_node_set_text(node, content);
            if (element.TokenTextOffset is int offset) Native.mml_node_set_token_text_offset(node, BytesBefore(offset, text));
        }

        try
        {
            Open(source, "");
            frames.Add(new Frame { Source = source });
            while (true)
            {
                Frame last = frames[^1];
                bool isWhole = count <= 4 * MathLimits.Nodes && size <= 4 << 20;
                int index = isWhole && frames.Count < Depth ? NextChild(last, ref passed) : -1;
                if (index >= 0)
                {
                    MathMLNode child = last.Source.Children[index];
                    frames[^1] = new Frame { Source = last.Source, Next = index + 1, HasShown = last.HasShown || !Annotations.Contains(child.Name) };
                    count++;
                    Open(child, last.Source.Text);
                    frames.Add(new Frame { Source = child });
                    continue;
                }
                MMLNode* done = (MMLNode*)open[^1];
                open.RemoveAt(open.Count - 1);
                frames.RemoveAt(frames.Count - 1);
                if (frames.Count == 0) return new Tree(done, sources, isWhole);
                Native.mml_node_add_child((MMLNode*)open[^1], done);
            }
        }
        catch
        {
            foreach (IntPtr node in open) Native.mml_node_free((MMLNode*)node);
            throw;
        }
    }

    /// <summary>
    /// Where the next child is that the core has a use for, or -1. After the one that stands for a
    /// <c>semantics</c> that is the first annotation of Presentation MathML alone.
    /// <paramref name="passed"/> bounds the search for it: one list of annotations may be under many
    /// parents.
    /// </summary>
    private static int NextChild(Frame frame, ref int passed)
    {
        IReadOnlyList<MathMLNode> children = frame.Source.Children;
        if (frame.Next >= children.Count || IsSilent(frame.Source)) return -1;
        if (frame.Source.Name != "semantics" || !frame.HasShown) return frame.Next;
        if (Annotations.Contains(children[frame.Next - 1].Name)) return -1;
        for (int index = frame.Next; index < children.Count && passed <= 4 * MathLimits.Nodes; index++)
        {
            passed++;
            if (IsPresentation(children[index])) return index;
        }
        return -1;
    }

    /// <summary>A place in <paramref name="text"/> that is given in UTF-16 units, in bytes of UTF-8. Inside a surrogate pair, before it.</summary>
    internal static long BytesBefore(int units, string text)
    {
        int place = Math.Clamp(units, 0, text.Length);
        if (place > 0 && place < text.Length && char.IsLowSurrogate(text[place]) && char.IsHighSurrogate(text[place - 1])) place--;
        return Encoding.UTF8.GetByteCount(text.AsSpan(0, place));
    }

    /// <summary>A place in <paramref name="text"/> that is given in bytes of UTF-8, in UTF-16 units.</summary>
    internal static int UnitsBefore(long bytes, string text)
    {
        long seen = 0;
        int index = 0;
        while (index < text.Length && seen < bytes)
        {
            char unit = text[index];
            if (char.IsHighSurrogate(unit) && index + 1 < text.Length && char.IsLowSurrogate(text[index + 1]))
            {
                seen += 4;
                index += 2;
                continue;
            }
            seen += unit < 0x80 ? 1 : unit < 0x800 ? 2 : 3;
            index++;
        }
        return index;
    }

    private sealed class Pending
    {
        public MMLNode* Node;
        public string Name = "";
        public Dictionary<string, string> Attributes = new();
        public string Text = "";
        public long Offset;
        public string ParentText = "";
        public readonly List<MathMLNode> Children = new();
        public nuint Next;
        public nuint Count;
    }

    [UnmanagedCallersOnly]
    private static void Visit(void* context, MMLString name, MMLString value)
    {
        try
        {
            var attributes = (Dictionary<string, string>)GCHandle.FromIntPtr((IntPtr)context).Target!;
            attributes[Native.Read(name)] = Native.Read(value);
        }
        catch
        {
            // Nothing may cross back into the core.
        }
    }

    private static Pending Begin(MMLNode* node, string parentText)
    {
        var attributes = new Dictionary<string, string>();
        GCHandle handle = GCHandle.Alloc(attributes);
        try
        {
            Native.mml_node_each_attribute(node, (void*)GCHandle.ToIntPtr(handle), &Visit);
        }
        finally
        {
            handle.Free();
        }
        return new Pending
        {
            Node = node,
            Name = Native.Read(Native.mml_node_name(node)),
            Attributes = attributes,
            Text = Native.Read(Native.mml_node_text(node)),
            Offset = Native.mml_node_token_text_offset(node),
            ParentText = parentText,
            Count = Native.mml_node_child_count(node),
        };
    }

    /// <summary>A tree that the parser made, whose depth it bounds.</summary>
    public static MathMLNode Decode(MMLNode* root)
    {
        var open = new List<Pending> { Begin(root, "") };
        while (true)
        {
            Pending last = open[^1];
            if (last.Next < last.Count)
            {
                MMLNode* child = Native.mml_node_child(last.Node, last.Next++);
                if (child == null) throw new MathLayoutException.InvalidMarkup("internal error");
                open.Add(Begin(child, last.Text));
                continue;
            }
            open.RemoveAt(open.Count - 1);
            int? offset = last.Offset >= 0 ? UnitsBefore(last.Offset, last.ParentText) : null;
            var node = new MathMLNode(last.Name, last.Attributes, last.Children, last.Text, offset);
            if (open.Count == 0) return node;
            open[^1].Children.Add(node);
        }
    }
}
