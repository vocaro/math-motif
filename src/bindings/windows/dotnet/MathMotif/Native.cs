using System;
using System.Runtime.InteropServices;
using System.Text;

namespace MathMotif;

// The core's C interface (src/capi/include/math_motif.h) and the Windows additions to it
// (src/bindings/windows/native/include/math_motif_windows.h), as the one native library exports them. A C bool is
// a byte, an enum a 32-bit integer and a size_t a nuint.

internal enum MMLStatus : int
{
    Ok,
    Unsupported,
    LimitExceeded,
    InvalidMarkup,
    InvalidArgument,
    Internal,
    FontUnavailable,
    ParserUnavailable,
}

// Opaque: only ever pointed to.
internal struct MMLNode { }
internal struct MMLSource { }
internal struct MMLElementBoxes { }
internal struct MMLTree { }
internal struct MMLText { }
internal struct MMLFonts { }
internal struct MMLLayout { }
internal struct MMLCatalog { }
internal struct MMLWFonts { }

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct MMLString
{
    public byte* Data;
    public nuint Length;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLRange
{
    public nuint Start, End;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLRect
{
    public double X, Y, Width, Height;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLVariation
{
    public uint Tag;
    public double Value;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLImage
{
    public MMLString Source;
    public double Width;
    public double Height;
    public uint Stretch;
    public double ItalicCorrection;
    public double TopAccentAttachment;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLColor
{
    public double Red, Green, Blue, Alpha;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct MMLStyle
{
    public double FontSize;
    public MMLColor Color;
    public byte Display;
    public byte ScriptForms;
    public double DeviceScale;
    public MMLImage* Images;
    public nuint ImageCount;
    public uint Links;
    public byte LinksAreUtf16;
    public MMLString Locale;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLMetrics
{
    public double Width, Ascent, Descent, AxisHeight, WidestUnbreakableWidth;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLPoint
{
    public double X, Y;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLRow
{
    public MMLPoint Origin;
    public double Width, Ascent, Descent;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLElement
{
    public MMLString Id;
    public MMLString Href;
    public MMLRect Frame;
    public long Index;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLCaret
{
    public nuint Element;
    public nuint Offset;
    public nuint Row;
    public MMLRect Line;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLFoundElement
{
    public nuint Row;
    public nuint Place;
    public double Distance;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLLink
{
    public nuint Command;
    public MMLRange Glyphs;
    public nuint Element;
    public byte HasText;
    public MMLRange Text;
    public MMLRect Frame;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLOrdinal
{
    public MMLString Index;
    public MMLString Name;
}

[StructLayout(LayoutKind.Sequential)]
internal struct MMLBlank
{
    public MMLString Id;
    public MMLString Words;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct MMLVocabulary
{
    public MMLString Language;
    public MMLString* Words;
    public uint AccentsBefore;
    public MMLOrdinal* Ordinals;
    public nuint OrdinalCount;
    public void* Context;
    public delegate* unmanaged<void*, int, MMLString*, nuint, long, byte, MMLText*, void> Compose;
    public delegate* unmanaged<void*, void> Release;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct MMLWPicture
{
    public MMLString Source;
    public byte* Pixels;
    public uint Width;
    public uint Height;
    public uint Stride;
    public byte IsMask;
}

internal static unsafe class Native
{
    private const string Library = "math_motif_windows";

    /// <summary>The version of the C interface that these declarations are written for: the header's MML_ABI_VERSION.</summary>
    private const uint InterfaceVersion = 13;

    /// <summary>
    /// Runs once, before the first of these functions is called. With a library of another interface that
    /// call, and every later one, throws a <see cref="TypeInitializationException"/> with the reason in it,
    /// so no structure of the wrong layout is read, and no list of words of another length is written.
    /// </summary>
    static Native()
    {
        CheckInterface(mml_abi_version());
        CheckCounts(mml_word_count(), mml_phrase_count());
    }

    private static void CheckInterface(uint version)
    {
        if (version == InterfaceVersion) return;
        throw new InvalidOperationException(
            $"The loaded {Library} library has version {version} of its C interface, and this MathMotif assembly needs version {InterfaceVersion}. "
            + "Use the assembly and the library of one release.");
    }

    /// <summary>
    /// The library reads and writes as many words as it has, whatever <see cref="MathWord"/> has, so one
    /// with another number of them, or of phrases, is refused.
    /// </summary>
    private static void CheckCounts(nuint words, nuint phrases)
    {
        int ownWords = Enum.GetValues<MathWord>().Length, ownPhrases = Enum.GetValues<MathPhrase>().Length;
        if (words == (nuint)ownWords && phrases == (nuint)ownPhrases) return;
        throw new InvalidOperationException(
            $"The loaded {Library} library has {words} words and {phrases} phrases for a vocabulary, and this MathMotif assembly has "
            + $"{ownWords} words and {ownPhrases} phrases. Use the assembly and the library of one release.");
    }

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint mml_abi_version();

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_word_count();

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_phrase_count();

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLString mml_text_string(MMLText* text);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_text_append(MMLText* text, MMLString addition);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_text_free(MMLText* text);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLStatus mml_node_parse_latex(byte* data, nuint length, MMLNode** result, MMLText** detail);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLStatus mml_node_parse_latex_with_source(
        byte* data, nuint length, byte isUtf16, MMLNode** result, MMLSource** source, long* offset, MMLText** detail);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_source_free(MMLSource* source);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern byte mml_source_element(MMLSource* source, nuint element, MMLRange* range);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern byte mml_source_text(MMLSource* source, nuint element, nuint start, nuint end, MMLRange* range);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_node_free(MMLNode* node);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLString mml_node_name(MMLNode* node);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLString mml_node_text(MMLNode* node);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_node_child_token_text_offsets_utf16(MMLNode* token, long* offsets, nuint count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_node_each_attribute(MMLNode* node, void* context, delegate* unmanaged<void*, MMLString, MMLString, void> visit);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_node_child_count(MMLNode* node);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLNode* mml_node_child(MMLNode* node, nuint index);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLTree* mml_tree_new();

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_tree_free(MMLTree* tree);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_tree_keep_places(MMLTree* tree);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern byte mml_tree_pass_over(MMLTree* tree, nuint count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern byte mml_tree_open(MMLTree* tree, MMLString name);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_tree_set_attribute(MMLTree* tree, MMLString name, MMLString value);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_tree_set_text(MMLTree* tree, MMLString text);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_tree_set_token_text_offset_utf16(MMLTree* tree, long offset);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern byte mml_tree_wants_child(MMLTree* tree);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_tree_close(MMLTree* tree);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLNode* mml_tree_node(MMLTree* tree);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLString mml_tree_exceeded(MMLTree* tree);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_tree_source_count(MMLTree* tree);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLString mml_tree_source(MMLTree* tree, nuint index);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLImage mml_image(MMLString source, double width, double height);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLStyle mml_style(double fontSize);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLStatus mml_layout_new(
        MMLNode* node, MMLFonts* fonts, MMLStyle* style, double maximumWidth, double firstRowMaximumWidth, MMLLayout** result, MMLText** detail);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_layout_free(MMLLayout* layout);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLMetrics mml_layout_metrics(MMLLayout* layout);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_layout_row_count(MMLLayout* layout);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLRow mml_layout_row(MMLLayout* layout, nuint index);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLElement* mml_layout_elements(MMLLayout* layout, nuint index, nuint* count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLLink* mml_layout_links(MMLLayout* layout, nuint index, nuint* count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLElementBoxes* mml_layout_element_boxes(MMLLayout* layout);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_element_boxes_free(MMLElementBoxes* boxes);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_carets(MMLElementBoxes* boxes, MMLCaret* output, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_nearest_caret(MMLElementBoxes* boxes, MMLPoint point, [MarshalAs(UnmanagedType.I1)] bool preferRight);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_selection_rects(MMLElementBoxes* boxes, nuint anchor, nuint focus, MMLRect* output, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_element_boxes_at(MMLElementBoxes* boxes, MMLPoint point, double distance, MMLFoundElement* found, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLCatalog* mml_catalog_new(MMLVocabulary* vocabularies, nuint count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool mml_builtin_words(MMLString language, MMLString* words, uint* accentsBefore);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLOrdinal mml_builtin_ordinal(MMLString language, nuint index);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLText* mml_builtin_compose(MMLString language, uint phrase, MMLString* parts, nuint count, long number, byte flag);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mml_catalog_free(MMLCatalog* catalog);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint mml_catalog_language_count(MMLCatalog* catalog);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLString mml_catalog_language(MMLCatalog* catalog, nuint index);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLText* mml_node_read_with_blanks(MMLNode* node, MMLString locale, MMLCatalog* catalog, MMLBlank* blanks, nuint blank_count, MMLText** language, MMLString* exceeded);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLWFonts* mmlw_fonts_new(MMLString name, MMLVariation* variations, nuint variationCount);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLWFonts* mmlw_fonts_new_from_file(MMLString path, uint index, MMLVariation* variations, nuint variationCount);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mmlw_fonts_free(MMLWFonts* fonts);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLFonts* mmlw_fonts_core(MMLWFonts* fonts);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern void mmlw_fonts_empty_cache();

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLStatus mmlw_node_parse(byte* data, nuint length, MMLNode** result, MMLText** detail);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern MMLStatus mmlw_node_parse_with_source(
        byte* data, nuint length, byte isUtf16, MMLNode** result, MMLSource** source, long* offset, MMLText** detail);

    // Only the Windows build of the library has these.

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern int mmlw_layout_draw(MMLLayout* layout, MMLWFonts* fonts, void* renderTarget, float x, float y, MMLWPicture* pictures, nuint pictureCount);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern int mmlw_layout_draw_row(
        MMLLayout* layout, MMLWFonts* fonts, nuint index, void* renderTarget, float x, float y, MMLWPicture* pictures, nuint pictureCount);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    public static extern int mmlw_layout_render(
        MMLLayout* layout, MMLWFonts* fonts, uint width, uint height, float x, float y, float scale, MMLColor background,
        MMLWPicture* pictures, nuint pictureCount, byte* pixels);

    /// <summary>The bound that the core names so, and <c>null</c> for no name of one.</summary>
    public static MathLimit? Limit(string? name) => name switch
    {
        "depth" => MathLimit.Depth,
        "nodes" => MathLimit.Nodes,
        "markup-nodes" => MathLimit.MarkupNodes,
        "element-attributes" => MathLimit.ElementAttributes,
        "attributes" => MathLimit.Attributes,
        "namespace-work" => MathLimit.NamespaceWork,
        "repeated-nodes" => MathLimit.RepeatedNodes,
        "text-length" => MathLimit.TextLength,
        "table-work" => MathLimit.TableWork,
        "text-work" => MathLimit.TextWork,
        "extent" => MathLimit.Extent,
        "markup-bytes" => MathLimit.MarkupBytes,
        _ => null,
    };

    /// <summary>The exception for a status, with the detail the core gave.</summary>
    public static MathLayoutException Failure(MMLStatus status, string? detail) => status switch
    {
        MMLStatus.Unsupported => new MathLayoutException.Unsupported(detail ?? ""),
        MMLStatus.LimitExceeded when Limit(detail) is MathLimit limit => new MathLayoutException.LimitExceeded(limit),
        MMLStatus.InvalidMarkup => new MathLayoutException.InvalidMarkup(detail ?? ""),
        MMLStatus.FontUnavailable => new MathLayoutException.FontUnavailable(),
        MMLStatus.ParserUnavailable => new MathLayoutException.ParserUnavailable(detail ?? ""),
        // A status that the core does not answer this library with, such as that of a missing argument, or a bound it does not name.
        _ => new MathLayoutException.Internal(),
    };

    /// <summary>The text, which the core owns.</summary>
    public static string Read(MMLString text) =>
        text.Length == 0 || text.Data == null ? "" : Encoding.UTF8.GetString(text.Data, checked((int)text.Length));

    /// <summary>The text's string, and frees it. Empty for none.</summary>
    public static string Take(MMLText* text)
    {
        if (text == null) return "";
        try
        {
            return Read(mml_text_string(text));
        }
        finally
        {
            mml_text_free(text);
        }
    }

    /// <summary>The exception for a status and the detail the core left, which this frees.</summary>
    public static MathLayoutException Failure(MMLStatus status, MMLText* detail) => Failure(status, detail == null ? null : Take(detail));
}

/// <summary>
/// UTF-8 for the native side, in memory that lasts until this is disposed: the strings that a call
/// needs all at once.
/// </summary>
internal sealed unsafe class Arena : IDisposable
{
    private readonly System.Collections.Generic.List<IntPtr> blocks = new();

    public MMLString Add(string text)
    {
        int length = Encoding.UTF8.GetByteCount(text);
        // At least one byte, so that a pointer is never NULL.
        byte* data = (byte*)System.Runtime.InteropServices.NativeMemory.Alloc((nuint)Math.Max(length, 1));
        blocks.Add((IntPtr)data);
        Encoding.UTF8.GetBytes(text, new Span<byte>(data, length));
        return new MMLString { Data = data, Length = (nuint)length };
    }

    /// <summary>Room for `count` of `T`, zeroed.</summary>
    public T* Allocate<T>(int count) where T : unmanaged
    {
        T* block = (T*)NativeMemory.AllocZeroed((nuint)Math.Max(count, 1), (nuint)sizeof(T));
        blocks.Add((IntPtr)block);
        return block;
    }

    public void Dispose()
    {
        foreach (IntPtr block in blocks) NativeMemory.Free((void*)block);
        blocks.Clear();
    }
}

/// <summary>
/// One string at a time as UTF-8, in a buffer that moves nowhere and is reused: the core copies what
/// it is given, so the tree's many strings need no memory each.
/// </summary>
internal sealed unsafe class Scratch
{
    private byte[] buffer = GC.AllocateArray<byte>(256, pinned: true);

    public MMLString Encode(string text)
    {
        int length = Encoding.UTF8.GetByteCount(text);
        if (length > buffer.Length) buffer = GC.AllocateArray<byte>(Math.Max(length, 2 * buffer.Length), pinned: true);
        Encoding.UTF8.GetBytes(text, buffer);
        return new MMLString { Data = (byte*)System.Runtime.CompilerServices.Unsafe.AsPointer(ref buffer[0]), Length = (nuint)length };
    }
}
