using System;
using System.Collections.Generic;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;

namespace MathMotif;

/// <summary>The core's layout and the fonts it is drawn with, freed with this.</summary>
internal sealed unsafe class LayoutHandle : SafeHandle
{
    private Fonts? fonts;
    private MMLElementBoxes* boxes;

    public LayoutHandle() : base(IntPtr.Zero, true)
    {
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    public MMLLayout* Pointer => (MMLLayout*)handle;

    public MMLWFonts* Fonts => fonts!.Pointer;

    /// <summary>The boxes of the layout's elements, null without any.</summary>
    public MMLElementBoxes* Boxes => boxes;

    /// <summary>Takes <paramref name="layout"/>, and a reference to its fonts that lasts as long.</summary>
    public void Take(MMLLayout* layout, Fonts fonts)
    {
        bool isHeld = false;
        fonts.DangerousAddRef(ref isHeld);
        this.fonts = fonts;
        SetHandle((IntPtr)layout);
        boxes = Native.mml_layout_element_boxes(layout);
    }

    protected override bool ReleaseHandle()
    {
        Native.mml_element_boxes_free(boxes);
        Native.mml_layout_free((MMLLayout*)handle);
        fonts!.DangerousRelease();
        return true;
    }
}

/// <summary>
/// A laid-out formula. Immutable and thread-safe: lay out off the UI thread, draw anywhere.
/// </summary>
/// <remarks>
/// It is one row unless the markup forces a line break or a host width or <c>math maxwidth</c>
/// requires one. Its box covers everything it draws, and each row's box everything that row draws, as
/// laid out. Direct2D may move a glyph onto its pixel grid and smooths its edges, so a host that clips to
/// a box leaves the margin around it that doc/user-guide.md#contracts gives.
///
/// Lengths are in the units of the style's font size, and y grows downward, as in Direct2D.
/// doc/user-guide.md#contracts compares this with the other bindings, and has lifetimes and errors.
///
/// The layout keeps the core's layout and its fonts, because drawing is done there: dispose it when it
/// is no longer drawn. Nothing else needs disposing.
/// </remarks>
public sealed unsafe class MathLayout : IDisposable
{
    private readonly LayoutHandle layout = new();
    private readonly KeyValuePair<string, MathImage>[] images;
    private int disposed;

    /// <summary>The width of the formula.</summary>
    public float Width { get; }

    /// <summary>Its height above the first row's baseline.</summary>
    public float Ascent { get; }

    /// <summary>Its height below the first row's baseline, down through the last row.</summary>
    public float Descent { get; }

    /// <summary>How far the math axis is above the baseline, at the style's font size (the MATH table's AxisHeight).</summary>
    public float AxisHeight { get; }

    /// <summary>
    /// The width of the widest unit that cannot break: the narrowest <c>maximumWidth</c> at which no
    /// row overflows. When it is more than the <c>maximumWidth</c> given, a row is wider than that, and
    /// a host scales the formula. Tables, fractions, radicals and enclosures count as they were laid
    /// out: wrapped as far as the width given asked, and where a row overflows all the same, as far as
    /// they go, so that a formula laid out again at this width fits it. A smaller authored
    /// <c>maxwidth</c> must also be removed or enlarged for that retry; this report does not override it.
    /// </summary>
    public float WidestUnbreakableWidth { get; }

    /// <summary>
    /// The lines of the formula, top to bottom. One, unless the markup forces a break or a host width or
    /// <c>math maxwidth</c> requires one.
    /// </summary>
    public IReadOnlyList<Row> Rows { get; }

    /// <summary>
    /// Where a row draws an element with an <c>id</c> or an <c>href</c>, or with <see cref="MathStyle.Links"/> any
    /// element.
    /// </summary>
    /// <param name="Id">The element's <c>id</c>; <c>null</c> when it has none, or an empty one.</param>
    /// <param name="Href">
    /// The element's <c>href</c>, as the markup has it (<c>xlink:href</c> is read as <c>href</c>);
    /// <c>null</c> when it has none, or an empty one.
    /// </param>
    /// <param name="Frame">
    /// The element's box from the left end of its row's baseline, y downward, as a row is from the
    /// layout's: the box it was laid out in, made larger to cover what it draws.
    /// </param>
    /// <param name="Index">
    /// The element's place in document order, where the root is 0 and every element of the tree counts;
    /// <c>null</c> without <see cref="MathStyle.Links"/>. <see cref="MathSource.ElementRange"/> has its markup.
    /// </param>
    public readonly record struct Element(string? Id, string? Href, RectangleF Frame, int? Index = null);

    /// <summary>What a glyph, a rule or another thing that a row draws is drawn for.</summary>
    /// <param name="Element">
    /// The element that draws it, by its place in document order, as <see cref="Element.Index"/> is: the
    /// <c>mfrac</c> for a fraction bar, the <c>msqrt</c> for a radical sign.
    /// </param>
    /// <param name="Text">
    /// The part of the element's <see cref="MathMLNode.Text"/> that it draws, in UTF-16 units. <c>null</c> for
    /// what draws no text, such as a rule, a radical sign and the quotation marks of an <c>ms</c>, and with
    /// <see cref="MathLinks.Elements"/>.
    /// </param>
    /// <param name="Frame">Its box from the left end of its row's baseline, y downward: for a glyph, its ink.</param>
    public readonly record struct Link(int Element, Range? Text, RectangleF Frame);

    /// <summary>
    /// An element at a point of a layout, or near it: see <see cref="ElementsAt"/>.
    /// </summary>
    /// <param name="Row">Which of the layout's <see cref="Rows"/> has the box that was found.</param>
    /// <param name="Element">
    /// The element, with that box: its <see cref="Element.Frame"/> is from the left end of that row's baseline.
    /// </param>
    /// <param name="Distance">How far the point is from the box: 0 in it and on its edges.</param>
    public readonly record struct FoundElement(int Row, Element Element, float Distance);

    /// <summary>
    /// One line of a formula. Metrics and elements remain valid after disposal of the owner; drawing requires it to be open.
    /// </summary>
    public sealed class Row
    {
        private readonly MathLayout owner;
        private readonly int index;

        internal Row(MathLayout owner, int index, float originX, float originY, float width, float ascent, float descent, IReadOnlyList<Element> elements,
            IReadOnlyList<Link> links)
        {
            this.owner = owner;
            this.index = index;
            OriginX = originX;
            OriginY = originY;
            Width = width;
            Ascent = ascent;
            Descent = descent;
            Elements = elements;
            Links = links;
        }

        /// <summary>The left end of this row's baseline, from the layout's baseline origin.</summary>
        public float OriginX { get; }

        /// <summary>The same, downward: positive for a row below the first.</summary>
        public float OriginY { get; }

        /// <summary>The row's own box: this wide, <see cref="Ascent"/> above and <see cref="Descent"/> below its baseline.</summary>
        public float Width { get; }

        public float Ascent { get; }

        public float Descent { get; }

        /// <summary>
        /// Where the row draws the marked elements, those with an <c>id</c> or an <c>href</c>, in
        /// document order: what a host needs to follow a click on a link (MathML 3, 6.4.4), or to put
        /// an assistive technology's cursor round a part of the formula.
        /// </summary>
        /// <remarks>
        /// An element has a place on each line it is on: on each row it breaks over, and on each line of
        /// a part that wraps, as a numerator or a table cell may. An operator that is repeated where a
        /// line breaks (<c>linebreakstyle="duplicate"</c>) has both of its places. An element that the
        /// row does not draw has none: one on another row, in an <c>mphantom</c>, not the selected child
        /// of its <c>maction</c>, or a space without a background.
        ///
        /// With <see cref="MathStyle.Links"/>, every element has its places, with an <c>id</c> or without, and one
        /// that has a box and draws nothing, such as an <c>mspace</c> or an <c>mphantom</c>, has that box.
        /// </remarks>
        public IReadOnlyList<Element> Elements { get; }

        /// <summary>
        /// What each thing that the row draws is drawn for, in the order in which it is drawn: empty unless
        /// <see cref="MathStyle.Links"/> asks for it.
        /// </summary>
        public IReadOnlyList<Link> Links { get; }

        /// <summary>
        /// Draws this row alone, into an <c>ID2D1RenderTarget</c>, between its <c>BeginDraw</c> and
        /// <c>EndDraw</c>: what a host does to put an inline formula's rows on consecutive text lines.
        /// The row's baseline starts at (<paramref name="x"/>, <paramref name="y"/>). The target's
        /// transform and other state are as they were afterward.
        /// </summary>
        /// <exception cref="PlatformNotSupportedException">The platform is not Windows.</exception>
        /// <exception cref="ArgumentException"><paramref name="renderTarget"/> is <see cref="IntPtr.Zero"/>.</exception>
        /// <exception cref="InvalidCastException"><paramref name="renderTarget"/> is a COM object that is no render target.</exception>
        /// <exception cref="System.Runtime.InteropServices.COMException">Direct2D or DirectWrite failed.</exception>
        public void Draw(IntPtr renderTarget, float x, float y) => owner.DrawRow(index, renderTarget, x, y);
    }

    /// <summary>
    /// Lays out <paramref name="root"/>, usually a <c>math</c> element (whose <c>display="block"</c>
    /// also selects display style).
    /// </summary>
    /// <remarks>
    /// Rows are no wider than <paramref name="maximumWidth"/>, and the first no wider than
    /// <paramref name="firstRowMaximumWidth"/>: the space left on the text line where an inline formula
    /// starts. Lines break where the markup forces them (<c>linebreak="newline"</c>, whatever the
    /// width) and otherwise at operators, at relations sooner than sums and at sums sooner than
    /// products (MathML 3, 3.1.7). Only a unit that cannot break makes a row wider: see
    /// <see cref="WidestUnbreakableWidth"/>. A top-level <c>math</c>'s valid <c>maxwidth</c> can further
    /// narrow either host width, never enlarge it. Percentages and unitless multiples use the finite
    /// host <paramref name="maximumWidth"/> as reference; absolute and font-relative lengths also work
    /// with an unbounded host.
    /// </remarks>
    /// <exception cref="MathLayoutException.Unsupported">An element outside presentation MathML's common subset.</exception>
    /// <exception cref="MathLayoutException">The markup cannot be laid out.</exception>
    /// <exception cref="MathLayoutException.FontUnavailable">The style's font cannot be read, or there is none for it.</exception>
    public MathLayout(MathMLNode root, MathStyle style, float maximumWidth = float.PositiveInfinity, float? firstRowMaximumWidth = null)
    {
        ArgumentNullException.ThrowIfNull(root);
        ArgumentNullException.ThrowIfNull(style);
        // A font that the core cannot read is as one that is not there.
        using Fonts fonts = Fonts.With(style) ?? throw new MathLayoutException.FontUnavailable();
        using Tree tree = Tree.From(root, style.Links != MathLinks.Off);
        if (tree.Exceeded is MathLimit limit) throw new MathLayoutException.LimitExceeded(limit);

        var resolved = new List<KeyValuePair<string, MathImage>>();
        if (style.ImageProvider is MathImageProvider provider)
        {
            foreach (string source in tree.Sources)
            {
                if (provider(source) is MathImage image) resolved.Add(new(source, image));
            }
        }
        images = resolved.ToArray();

        using var arena = new Arena();
        MMLImage* sizes = arena.Allocate<MMLImage>(images.Length);
        for (int index = 0; index < images.Length; index++)
        {
            MathImage image = images[index].Value;
            sizes[index] = Native.mml_image(arena.Add(images[index].Key), image.LogicalSize.Width, image.LogicalSize.Height);
            sizes[index].Stretch = image.StretchDirection switch
            {
                MathImageStretchDirection.Horizontal => 1u,
                MathImageStretchDirection.Vertical => 2u,
                _ => 0u,
            };
            sizes[index].ItalicCorrection = image.ItalicCorrection ?? double.NaN;
            sizes[index].TopAccentAttachment = image.TopAccentAttachment ?? double.NaN;
        }
        MMLStyle native = Native.mml_style(style.FontSize);
        native.Color = new MMLColor { Red = style.Color.Red, Green = style.Color.Green, Blue = style.Color.Blue, Alpha = style.Color.Alpha };
        native.Display = style.IsDisplay ? (byte)1 : (byte)0;
        native.ScriptForms = 1;
        native.DeviceScale = style.MathDeviceScale ?? 0.0;
        native.Images = sizes;
        native.ImageCount = (nuint)images.Length;
        native.Links = (uint)style.Links;
        native.LinksAreUtf16 = 1;
        native.Locale = arena.Add(style.Locale?.Name ?? "");

        MMLLayout* made = null;
        MMLText* detail = null;
        MMLStatus status = Native.mml_layout_new(
            tree.Root, fonts.Core, &native, maximumWidth, firstRowMaximumWidth ?? double.NaN, &made, &detail);
        if (made == null)
        {
            throw Native.Failure(status, detail);
        }
        Native.mml_text_free(detail);
        layout.Take(made, fonts);

        MMLMetrics metrics = Native.mml_layout_metrics(made);
        Width = (float)metrics.Width;
        Ascent = (float)metrics.Ascent;
        Descent = (float)metrics.Descent;
        AxisHeight = (float)metrics.AxisHeight;
        WidestUnbreakableWidth = (float)metrics.WidestUnbreakableWidth;
        int count = checked((int)Native.mml_layout_row_count(made));
        var rows = new Row[count];
        for (int index = 0; index < count; index++)
        {
            MMLRow row = Native.mml_layout_row(made, (nuint)index);
            nuint marked = 0;
            MMLElement* placed = Native.mml_layout_elements(made, (nuint)index, &marked);
            var elements = new Element[checked((int)marked)];
            for (int element = 0; element < elements.Length; element++)
            {
                // The core has an empty text for an attribute the element does not have.
                string id = Native.Read(placed[element].Id), href = Native.Read(placed[element].Href);
                elements[element] = new Element(id.Length == 0 ? null : id, href.Length == 0 ? null : href,
                    Box(placed[element].Frame), placed[element].Index >= 0 ? checked((int)placed[element].Index) : null);
            }
            nuint linked = 0;
            MMLLink* drawn = Native.mml_layout_links(made, (nuint)index, &linked);
            Link[] links = linked == 0 ? Array.Empty<Link>() : new Link[checked((int)linked)];
            for (int link = 0; link < links.Length; link++)
            {
                MMLRange text = drawn[link].Text;
                links[link] = new Link(checked((int)drawn[link].Element), drawn[link].HasText != 0 ? checked((int)text.Start..(int)text.End) : null, Box(drawn[link].Frame));
            }
            // The core's y is up; this one's is down.
            rows[index] = new Row(this, index, (float)row.Origin.X, (float)(0.0 - row.Origin.Y), (float)row.Width, (float)row.Ascent, (float)row.Descent,
                Array.AsReadOnly(elements), Array.AsReadOnly(links));
        }
        Rows = Array.AsReadOnly(rows);
    }

    /// <summary>A rectangle of the core's, whose y is up.</summary>
    private static RectangleF Box(MMLRect frame) =>
        new((float)frame.X, (float)(0.0 - (frame.Y + frame.Height)), (float)frame.Width, (float)frame.Height);

    /// <summary>
    /// Lets go of the fonts that the library keeps for the next layout: the 16 math fonts that were used
    /// last, and the fonts they fell back to.
    /// </summary>
    /// <remarks>
    /// A layout keeps its own until it is disposed. The next layout finds and reads its font again, so call
    /// this after a font file has changed or a font was installed, or to free the memory. The process has one
    /// such cache, which the C++ package shares. Any thread may call this, also while others lay out.
    /// </remarks>
    public static void EmptyFontCache() => Native.mmlw_fonts_empty_cache();

    /// <summary>Insertion line from the first baseline, y down. Offset counts UTF-16 units.</summary>
    public readonly record struct Caret(int Element, int Offset, int Row, RectangleF Line);

    /// <summary>Insertion positions in reading order with character links.</summary>
    public IReadOnlyList<Caret> Carets
    {
        get
        {
            ThrowIfDisposed();
            bool held = false;
            try
            {
                layout.DangerousAddRef(ref held);
                int count = checked((int)Native.mml_carets(layout.Boxes, null, 0));
                var stops = new MMLCaret[count];
                fixed (MMLCaret* data = stops) Native.mml_carets(layout.Boxes, data, (nuint)count);
                return Array.ConvertAll(stops, stop => new Caret(checked((int)stop.Element), checked((int)stop.Offset),
                    checked((int)stop.Row), Box(stop.Line)));
            }
            finally
            {
                if (held) layout.DangerousRelease();
            }
        }
    }

    /// <summary>Nearest index, preferring the left or right side at ties.</summary>
    public int? NearestCaret(float x, float y, bool preferRight = false, float originX = 0, float originY = 0)
    {
        ThrowIfDisposed();
        bool held = false;
        try
        {
            layout.DangerousAddRef(ref held);
            var point = new MMLPoint { X = (double)x - originX, Y = (double)originY - y };
            nuint index = Native.mml_nearest_caret(layout.Boxes, point, preferRight ? (byte)1 : (byte)0);
            return index == nuint.MaxValue ? null : checked((int)index);
        }
        finally
        {
            if (held) layout.DangerousRelease();
        }
    }

    /// <summary>Highlights between two caret indices, from the first baseline.</summary>
    public IReadOnlyList<RectangleF> SelectionRects(int anchor, int focus)
    {
        ThrowIfDisposed();
        if (anchor < 0 || focus < 0) return Array.Empty<RectangleF>();
        bool held = false;
        try
        {
            layout.DangerousAddRef(ref held);
            int count = checked((int)Native.mml_selection_rects(layout.Boxes, (nuint)anchor, (nuint)focus, null, 0));
            var rects = new MMLRect[count];
            fixed (MMLRect* data = rects) Native.mml_selection_rects(layout.Boxes, (nuint)anchor, (nuint)focus, data, (nuint)count);
            return Array.ConvertAll(rects, Box);
        }
        finally
        {
            if (held) layout.DangerousRelease();
        }
    }

    /// <summary>
    /// The elements whose boxes are no farther than <paramref name="distance"/> from the point
    /// (<paramref name="x"/>, <paramref name="y"/>), in a drawing whose first row's baseline starts at
    /// (<paramref name="originX"/>, <paramref name="originY"/>): the <c>x</c> and the <c>y</c> that
    /// <see cref="Draw"/> takes. A finger needs a <paramref name="distance"/>, as a script is smaller than it.
    /// </summary>
    /// <remarks>
    /// The closest is first. Of those that are as close, the one that comes later in the document is first,
    /// so that an element is before those that hold it. For the link to follow, take the first with an
    /// <c>href</c>. An element with several boxes, as one that breaks over rows has, is there once, with its
    /// closest.
    ///
    /// These are the elements of <see cref="Rows"/>: those with an <c>id</c> or an <c>href</c>, or with
    /// <see cref="MathStyle.Links"/> every one. Nothing is found for a point that is not finite, and for a
    /// <paramref name="distance"/> that is negative or not a number. An infinite <paramref name="distance"/>
    /// finds them all. See doc/user-guide.md#elements-at-a-point. Every platform has it, unlike drawing.
    /// </remarks>
    /// <exception cref="ObjectDisposedException">The layout is disposed.</exception>
    public IReadOnlyList<FoundElement> ElementsAt(float x, float y, float distance = 0, float originX = 0, float originY = 0)
    {
        ThrowIfDisposed();
        int count = 0;
        foreach (Row row in Rows) count = checked(count + row.Elements.Count);
        if (count == 0) return Array.Empty<FoundElement>();
        var places = new MMLFoundElement[count];
        int length;
        bool isHeld = false;
        layout.DangerousAddRef(ref isHeld);
        try
        {
            // The core's y is up.
            var point = new MMLPoint { X = (double)x - originX, Y = (double)originY - y };
            fixed (MMLFoundElement* found = places)
            {
                length = Math.Min(count, checked((int)Native.mml_element_boxes_at(layout.Boxes, point, distance, found, (nuint)count)));
            }
        }
        finally
        {
            if (isHeld) layout.DangerousRelease();
        }
        var elements = new FoundElement[length];
        for (int index = 0; index < length; index++)
        {
            int row = (int)places[index].Row;
            elements[index] = new FoundElement(row, Rows[row].Elements[(int)places[index].Place], (float)places[index].Distance);
        }
        return Array.AsReadOnly(elements);
    }

    /// <summary>
    /// Draws every row at its origin from (<paramref name="x"/>, <paramref name="y"/>), the left end of
    /// the first row's baseline unless that row is indented, into an <c>ID2D1RenderTarget</c> between
    /// its <c>BeginDraw</c> and <c>EndDraw</c>.
    /// </summary>
    /// <exception cref="PlatformNotSupportedException">The platform is not Windows.</exception>
    /// <exception cref="ArgumentException"><paramref name="renderTarget"/> is <see cref="IntPtr.Zero"/>.</exception>
    /// <exception cref="InvalidCastException"><paramref name="renderTarget"/> is a COM object that is no render target.</exception>
    /// <exception cref="System.Runtime.InteropServices.COMException">Direct2D or DirectWrite failed.</exception>
    public void Draw(IntPtr renderTarget, float x, float y)
    {
        ThrowIfDisposed();
        RequireWindows();
        bool isHeld = false;
        layout.DangerousAddRef(ref isHeld);
        try
        {
            using var pictures = new Pictures(images);
            int result = Native.mmlw_layout_draw(layout.Pointer, layout.Fonts, (void*)renderTarget, x, y, pictures.Pointer, pictures.Count);
            Marshal.ThrowExceptionForHR(result);
        }
        finally
        {
            if (isHeld) layout.DangerousRelease();
        }
    }

    /// <summary>
    /// Draws the formula into pixels, for a host without a render target: <paramref name="height"/> rows
    /// of <paramref name="width"/> pixels from the top, four bytes each, blue, green, red and alpha, with
    /// the colors multiplied by the alpha. The first row's baseline starts at (<paramref name="x"/>,
    /// <paramref name="y"/>) in the layout's units, of which each is <paramref name="scale"/> pixels, over
    /// <paramref name="background"/>.
    /// </summary>
    /// <exception cref="PlatformNotSupportedException">The platform is not Windows.</exception>
    /// <exception cref="System.Runtime.InteropServices.COMException">Direct2D or DirectWrite failed.</exception>
    public byte[] Render(int width, int height, float x, float y, float scale, MathColor background)
    {
        ThrowIfDisposed();
        ArgumentOutOfRangeException.ThrowIfNegativeOrZero(width);
        ArgumentOutOfRangeException.ThrowIfNegativeOrZero(height);
        RequireWindows();
        var pixels = new byte[checked(width * height * 4)];
        bool isHeld = false;
        layout.DangerousAddRef(ref isHeld);
        try
        {
            using var pictures = new Pictures(images);
            var color = new MMLColor { Red = background.Red, Green = background.Green, Blue = background.Blue, Alpha = background.Alpha };
            int result;
            fixed (byte* destination = pixels)
            {
                result = Native.mmlw_layout_render(
                    layout.Pointer, layout.Fonts, (uint)width, (uint)height, x, y, scale, color, pictures.Pointer, pictures.Count, destination);
            }
            Marshal.ThrowExceptionForHR(result);
        }
        finally
        {
            if (isHeld) layout.DangerousRelease();
        }
        return pixels;
    }

    public void Dispose()
    {
        if (Interlocked.Exchange(ref disposed, 1) == 0) layout.Dispose();
    }

    private void ThrowIfDisposed() => ObjectDisposedException.ThrowIf(Volatile.Read(ref disposed) != 0, this);

    private static void RequireWindows()
    {
        if (!OperatingSystem.IsWindows()) throw new PlatformNotSupportedException("Drawing needs Direct2D, which only Windows has.");
    }

    private void DrawRow(int index, IntPtr renderTarget, float x, float y)
    {
        ThrowIfDisposed();
        RequireWindows();
        bool isHeld = false;
        layout.DangerousAddRef(ref isHeld);
        try
        {
            using var pictures = new Pictures(images);
            int result = Native.mmlw_layout_draw_row(layout.Pointer, layout.Fonts, (nuint)index, (void*)renderTarget, x, y, pictures.Pointer, pictures.Count);
            Marshal.ThrowExceptionForHR(result);
        }
        finally
        {
            if (isHeld) layout.DangerousRelease();
        }
    }

    /// <summary>The images of a layout as the library draws them: their pixels held where they are, for as long as this is.</summary>
    private sealed class Pictures : IDisposable
    {
        private readonly Arena arena = new();
        private readonly List<System.Buffers.MemoryHandle> pins = new();

        public MMLWPicture* Pointer { get; }

        public nuint Count { get; }

        public Pictures(KeyValuePair<string, MathImage>[] images)
        {
            Count = (nuint)images.Length;
            pins.EnsureCapacity(images.Length);
            try
            {
                Pointer = arena.Allocate<MMLWPicture>(images.Length);
                for (int index = 0; index < images.Length; index++)
                {
                    MathImage image = images[index].Value;
                    System.Buffers.MemoryHandle pin = image.DrawingPixels.Pin();
                    pins.Add(pin);
                    Pointer[index] = new MMLWPicture
                    {
                        Source = arena.Add(images[index].Key),
                        Pixels = (byte*)pin.Pointer,
                        Width = (uint)image.PixelWidth,
                        Height = (uint)image.PixelHeight,
                        Stride = (uint)image.Stride,
                        IsMask = image.IsMask ? (byte)1 : (byte)0,
                    };
                }
            }
            catch
            {
                Dispose();
                throw;
            }
        }

        public void Dispose()
        {
            foreach (System.Buffers.MemoryHandle pin in pins) pin.Dispose();
            arena.Dispose();
        }
    }
}
