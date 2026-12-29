using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Drawing;
using System.Globalization;

namespace MathMotif;

/// <summary>An sRGB color, each component from 0 through 1, not premultiplied.</summary>
public readonly record struct MathColor(float Red, float Green, float Blue, float Alpha = 1f)
{
    public static MathColor Black { get; } = new(0f, 0f, 0f, 1f);

    public static MathColor White { get; } = new(1f, 1f, 1f, 1f);
}

/// <summary>A renderer-specific image operator stretch axis; it does not itself enable stretching.</summary>
public enum MathImageStretchDirection
{
    Horizontal,
    Vertical,
}

/// <summary>How an image's pixels are laid out.</summary>
public enum MathImagePixelFormat
{
    /// <summary>Four bytes a pixel: blue, green, red and alpha, with the colors multiplied by the alpha.</summary>
    PremultipliedBgra,

    /// <summary>One byte of alpha a pixel: a mask, filled with its token's color.</summary>
    Alpha,
}

/// <summary>
/// An <c>mglyph</c> image and its intrinsic size in the layout's units, independent of its pixel
/// dimensions. <c>width</c> and <c>height</c> in the markup override this size; a single dimension
/// preserves its aspect ratio. Percentages and unitless multiples refer to this size.
/// </summary>
public sealed class MathImage
{
    private readonly byte[] pixels;

    /// <summary>An independent copy of the pixels, with rows <see cref="Stride"/> bytes apart.</summary>
    public ReadOnlyMemory<byte> Pixels => pixels.AsSpan().ToArray();

    internal ReadOnlyMemory<byte> DrawingPixels => pixels;

    public int PixelWidth { get; }

    public int PixelHeight { get; }

    /// <summary>Bytes from the start of one row to the start of the next.</summary>
    public int Stride { get; }

    public MathImagePixelFormat Format { get; }

    /// <summary>Whether the image is a mask, which is filled with its token's color.</summary>
    public bool IsMask => Format == MathImagePixelFormat.Alpha;

    public SizeF LogicalSize { get; }

    /// <summary>
    /// Renderer extension for an image-only <c>mo</c>. The <c>mo</c>'s <c>imagestretchdirection</c>
    /// attribute takes precedence, followed by operator text, then this source hint. Direction alone
    /// never enables stretching: <c>stretchy="true"</c> remains required.
    /// </summary>
    public MathImageStretchDirection? StretchDirection { get; }

    /// <summary>
    /// Physical right-side script clearance in intrinsic logical units, added to the image advance.
    /// Finite values from zero through the logical width are accepted; others ignored.
    /// </summary>
    public float? ItalicCorrection { get; }

    /// <summary>
    /// Accent attachment x from the physical left image edge in intrinsic logical units, accepted and
    /// ignored as the italic correction is. It is not mirrored by RTL placement. Source metrics apply
    /// only to a token containing exactly one image.
    /// </summary>
    public float? TopAccentAttachment { get; }

    /// <summary>
    /// <paramref name="scale"/> is pixels per unit. For example, a 40-by-20 image at scale 2 occupies 20
    /// by 10. A nonpositive or nonfinite scale, or a resulting size that is nonpositive or nonfinite,
    /// falls back to one pixel per unit.
    /// </summary>
    /// <exception cref="ArgumentException">The pixels are fewer than the width, height and stride need.</exception>
    public MathImage(
        ReadOnlyMemory<byte> pixels, int pixelWidth, int pixelHeight, int stride, MathImagePixelFormat format,
        float scale = 1f, MathImageStretchDirection? stretchDirection = null, float? italicCorrection = null, float? topAccentAttachment = null)
        : this(
            pixels, pixelWidth, pixelHeight, stride, format,
            float.IsFinite(scale) && scale > 0 ? pixelWidth / scale : 0f,
            float.IsFinite(scale) && scale > 0 ? pixelHeight / scale : 0f,
            stretchDirection, italicCorrection, topAccentAttachment)
    {
    }

    /// <summary>
    /// An explicit intrinsic size, which may have a different aspect ratio from the pixels. If either
    /// dimension is nonpositive or nonfinite, both fall back to pixel dimensions.
    /// </summary>
    public MathImage(
        ReadOnlyMemory<byte> pixels, int pixelWidth, int pixelHeight, int stride, MathImagePixelFormat format,
        SizeF logicalSize, MathImageStretchDirection? stretchDirection = null, float? italicCorrection = null, float? topAccentAttachment = null)
        : this(pixels, pixelWidth, pixelHeight, stride, format, logicalSize.Width, logicalSize.Height, stretchDirection, italicCorrection, topAccentAttachment)
    {
    }

    private MathImage(
        ReadOnlyMemory<byte> pixels, int pixelWidth, int pixelHeight, int stride, MathImagePixelFormat format,
        float width, float height, MathImageStretchDirection? stretchDirection, float? italicCorrection, float? topAccentAttachment)
    {
        if (pixelWidth <= 0 || pixelHeight <= 0) throw new ArgumentOutOfRangeException(nameof(pixelWidth), "An image has pixels.");
        long row = (long)pixelWidth * (format == MathImagePixelFormat.Alpha ? 1 : 4);
        if (stride < row) throw new ArgumentOutOfRangeException(nameof(stride), "A row is wider than the stride.");
        if (pixels.Length < (long)(pixelHeight - 1) * stride + row) throw new ArgumentException("There are fewer pixels than the size says.", nameof(pixels));
        this.pixels = pixels.ToArray();
        PixelWidth = pixelWidth;
        PixelHeight = pixelHeight;
        Stride = stride;
        Format = format;
        LogicalSize = float.IsFinite(width) && width > 0 && float.IsFinite(height) && height > 0 ? new SizeF(width, height) : new SizeF(pixelWidth, pixelHeight);
        StretchDirection = stretchDirection;
        ItalicCorrection = Bounded(italicCorrection);
        TopAccentAttachment = Bounded(topAccentAttachment);
    }

    private float? Bounded(float? metric) => metric is float value && float.IsFinite(value) && value >= 0 && value <= LogicalSize.Width ? value : null;
}

/// <summary>
/// Resolves an <c>mglyph</c>'s <c>src</c> to its image.
/// </summary>
/// <remarks>
/// Layout calls it on the thread that lays out, at most once for each distinct <c>src</c> in a
/// formula, before it lays out, and passes <c>src</c> as written: resolving it against the document's
/// base URL is left to the host, and so is refusing what the document may not read, since
/// <c>src</c> is as untrusted as the markup. Returning <c>null</c> draws the <c>mglyph</c>'s
/// <c>alt</c> text instead. An exception ends the layout, whose constructor throws it.
/// </remarks>
public delegate MathImage? MathImageProvider(string source);

/// <summary>What a layout tells of the elements that its drawing is of. A drawing is the same with each.</summary>
public enum MathLinks
{
    /// <summary>
    /// Where the elements with an <c>id</c> or an <c>href</c> are: <see cref="MathLayout.Row.Elements"/>. It has
    /// no links.
    /// </summary>
    Off,

    /// <summary>Where every element is, and a link for each thing drawn to the element that it is drawn for.</summary>
    Elements,

    /// <summary>
    /// Where every element is, and a link for each glyph, or for the glyphs that draw one character, to the part
    /// of an element's text that it draws. Takes more memory than <see cref="Elements"/>.
    /// </summary>
    Characters,
}

/// <summary>
/// What a host asks of a formula.
/// </summary>
/// <remarks>
/// Lengths are in the units the host draws in, usually Direct2D's device-independent pixels, and
/// everything a layout reports is in the same units.
/// </remarks>
/// <param name="FontSize">The surrounding text's font size.</param>
public sealed record MathStyle(float FontSize)
{
    /// <summary>The color of the formula, unless the markup says another.</summary>
    public MathColor Color { get; init; } = MathColor.Black;

    /// <summary><c>display="block"</c> (or <c>displaystyle="true"</c> at the root).</summary>
    public bool IsDisplay { get; init; }

    /// <summary>
    /// The PostScript name of an installed OpenType MATH font. <c>null</c>, or a font that is not
    /// installed, uses the first that is installed of STIX Two Math, Latin Modern Math and Cambria Math,
    /// which Windows comes with, and without those a serif. A font without a MATH table still lays out,
    /// with built-in constants and drawn stretchy operators.
    /// </summary>
    public string? FontName { get; init; }

    /// <summary>
    /// The path of a font file, which need not be installed. It wins over <see cref="FontName"/>. The file is
    /// read into memory and closed. After it has changed, call <see cref="MathLayout.EmptyFontCache"/>.
    /// </summary>
    public string? FontFile { get; init; }

    /// <summary>The face to use of a font file that is a collection.</summary>
    public int FontFaceIndex { get; init; }

    /// <summary>
    /// OpenType variation-axis tags (for example 0x77676874 for <c>wght</c>), in user coordinates.
    /// The dictionary is snapshotted when set. Equal styles have the same variation settings.
    /// </summary>
    public IReadOnlyDictionary<uint, float>? FontVariations
    {
        get => fontVariations;
        init => fontVariations = value == null ? null : new VariationSettings(value);
    }

    private readonly VariationSettings? fontVariations;

    /// <summary>An immutable dictionary with order-independent value equality for the style record.</summary>
    private sealed class VariationSettings(IReadOnlyDictionary<uint, float> settings)
        : ReadOnlyDictionary<uint, float>(new Dictionary<uint, float>(settings)), IEquatable<VariationSettings>
    {
        public bool Equals(VariationSettings? other)
        {
            if (ReferenceEquals(this, other)) return true;
            if (other == null || Count != other.Count) return false;
            foreach (var pair in this)
                if (!other.TryGetValue(pair.Key, out float value) || !pair.Value.Equals(value)) return false;
            return true;
        }

        public override bool Equals(object? other) => other is VariationSettings settings && Equals(settings);

        public override int GetHashCode()
        {
            int hash = 0;
            foreach (var pair in this) hash += HashCode.Combine(pair.Key, pair.Value);
            return hash;
        }
    }

    /// <summary>
    /// Opt-in MATH Device corrections at this fixed number of output pixels per unit. <c>null</c>
    /// ignores Device records. Valid scales are 1/64 through 64; invalid values act as <c>null</c>. PPEM
    /// is the nearest integer to the inherited font size times this scale. Layout geometry is fixed
    /// during construction and remains the same when drawn into another target.
    /// </summary>
    public float? MathDeviceScale { get; init; }

    /// <summary>
    /// Images for <c>mglyph</c> elements with <c>src</c>; <c>null</c> uses their <c>alt</c> text. Legacy
    /// font/index glyphs resolve independently of this provider. A provider has no value to compare,
    /// so two are equal only when they are the same delegate: keep one and reuse it.
    /// </summary>
    public MathImageProvider? ImageProvider { get; init; }

    /// <summary>
    /// What the layout tells of the elements that its drawing is of. See doc/user-guide.md#links-to-the-source.
    /// </summary>
    public MathLinks Links { get; init; }

    /// <summary>
    /// The language of the words that Content MathML's <c>piecewise</c> is drawn with, such as "if". The nearest
    /// <c>xml:lang</c> or <c>lang</c> in the markup counts before it. <c>null</c>, and a language without words, is
    /// English. See doc/user-guide.md#the-words-of-piecewise.
    /// </summary>
    public CultureInfo? Locale { get; init; }
}
