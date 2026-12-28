using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;

namespace MathMotif;

/// <summary>
/// A layout's reference to the fonts it is laid out and drawn with: the math font and, on Windows, the fonts
/// DirectWrite falls back to. The library keeps fonts for the next layout, so equal styles share them.
/// </summary>
internal sealed unsafe class Fonts : SafeHandle
{
    private Fonts() : base(IntPtr.Zero, true)
    {
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    /// <summary>The fonts as the library's drawing takes them.</summary>
    public MMLWFonts* Pointer => (MMLWFonts*)handle;

    /// <summary>The fonts as the core's layout takes them.</summary>
    public MMLFonts* Core => Native.mmlw_fonts_core(Pointer);

    protected override bool ReleaseHandle()
    {
        Native.mmlw_fonts_free((MMLWFonts*)handle);
        return true;
    }

    /// <summary>The fonts for a style. <c>null</c> when no font can be had.</summary>
    public static Fonts? With(MathStyle style)
    {
        if (style.FontFaceIndex < 0) return null;
        // Without Windows there is only a font file.
        if (style.FontFile == null && !OperatingSystem.IsWindows()) throw new PlatformNotSupportedException("Without Windows, a style needs a FontFile.");
        MMLVariation[] variations = Variations(style.FontVariations);
        var fonts = new Fonts();
        using var arena = new Arena();
        fixed (MMLVariation* settings = variations)
        {
            nuint count = (nuint)variations.Length;
            MMLWFonts* made = style.FontFile is string file
                ? Native.mmlw_fonts_new_from_file(arena.Add(file), (uint)style.FontFaceIndex, settings, count)
                : Native.mmlw_fonts_new(arena.Add(style.FontName ?? ""), settings, count);
            fonts.SetHandle((IntPtr)made);
        }
        return fonts.IsInvalid ? null : fonts;
    }

    /// <summary>The settings in the order of their tags: of more than a face may have, the library takes the first.</summary>
    private static MMLVariation[] Variations(IReadOnlyDictionary<uint, float>? settings)
    {
        if (settings == null) return Array.Empty<MMLVariation>();
        return settings.OrderBy(pair => pair.Key).Select(pair => new MMLVariation { Tag = pair.Key, Value = pair.Value }).ToArray();
    }
}
