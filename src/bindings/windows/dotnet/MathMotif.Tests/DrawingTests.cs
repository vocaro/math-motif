using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

/// <summary>What only the Windows build of the library does: it first runs in CI.</summary>
public sealed class DrawingTests
{
    private static readonly MathColor White = new(1f, 1f, 1f, 1f);

    /// <summary>The box of the pixels that are not white, as left, top, right and bottom, or null when all are.</summary>
    private static (int Left, int Top, int Right, int Bottom)? Ink(byte[] pixels, int width, int height)
    {
        (int Left, int Top, int Right, int Bottom)? box = null;
        for (int y = 0; y < height; y++)
        {
            for (int x = 0; x < width; x++)
            {
                int place = 4 * (y * width + x);
                if (pixels[place] == 255 && pixels[place + 1] == 255 && pixels[place + 2] == 255 && pixels[place + 3] == 255) continue;
                box = box is var (left, top, right, bottom)
                    ? (Math.Min(left, x), Math.Min(top, y), Math.Max(right, x + 1), Math.Max(bottom, y + 1))
                    : (x, y, x + 1, y + 1);
            }
        }
        return box;
    }

    /// <summary>Blue, green, red and alpha of a pixel.</summary>
    private static (byte B, byte G, byte R, byte A) Pixel(byte[] pixels, int width, int x, int y)
    {
        int place = 4 * (y * width + x);
        return (pixels[place], pixels[place + 1], pixels[place + 2], pixels[place + 3]);
    }

    private static byte[] Solid(int width, int height, byte blue, byte green, byte red)
    {
        var pixels = new byte[width * height * 4];
        for (int place = 0; place < pixels.Length; place += 4) (pixels[place], pixels[place + 1], pixels[place + 2], pixels[place + 3]) = (blue, green, red, 255);
        return pixels;
    }

    [Test(WindowsOnly = true)]
    public void TheDefaultFontLaysOut()
    {
        using var layout = new MathLayout(Formula("<math><mfrac><mi>a</mi><mn>2</mn></mfrac></math>"), new MathStyle(20f));
        Check.True(layout.Width > 0 && layout.Ascent > 0 && layout.Descent > 0);
    }

    /// <summary>Ahem's glyph at 20 units is a square from 16 above the baseline to 4 below.</summary>
    [Test(WindowsOnly = true)]
    public void AGlyphIsDrawnWhereTheLayoutSays()
    {
        using var layout = new MathLayout(Formula("<math><mn>1</mn></math>"), Style());
        byte[] pixels = layout.Render(60, 60, 10f, 30f, 1f, White);
        Check.Equal(60 * 60 * 4, pixels.Length);
        Check.Equal<(int, int, int, int)?>((10, 14, 30, 34), Ink(pixels, 60, 60));
        Check.Equal(((byte)0, (byte)0, (byte)0, (byte)255), Pixel(pixels, 60, 20, 24));
        Check.Equal(((byte)0, (byte)0, (byte)0, (byte)255), Pixel(pixels, 60, 10, 14));
        Check.Equal(((byte)0, (byte)0, (byte)0, (byte)255), Pixel(pixels, 60, 29, 33));
    }

    [Test(WindowsOnly = true)]
    public void ATextInOtherScriptsAndAnEmojiLayOut()
    {
        foreach (string text in new[] { "数学", "שלום", "مرحبا", "😀", "𝑥" })
        {
            using var layout = new MathLayout(Formula($"<math><mtext>{text}</mtext></math>"), new MathStyle(20f));
            Check.True(layout.Width > 0, text);
        }
    }

    [Test(WindowsOnly = true)]
    public void AnImageFromAProviderIsDrawn()
    {
        byte[] blue = Solid(40, 20, 255, 0, 0);
        var asked = new List<string>();
        MathImageProvider provider = source =>
        {
            asked.Add(source);
            return source == "blue" ? new MathImage(blue, 40, 20, 160, MathImagePixelFormat.PremultipliedBgra, scale: 4f) : null;
        };
        const string markup = """<math><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="none" alt="1"/></mi></math>""";
        using var layout = new MathLayout(Formula(markup), Style(images: provider));
        Check.SequenceEqual(new[] { "blue", "none" }, asked);
        byte[] pixels = layout.Render(100, 50, 0f, 30f, 1f, White);
        // The first image is 10 by 5 on the baseline.
        Check.Equal(((byte)255, (byte)0, (byte)0, (byte)255), Pixel(pixels, 100, 5, 27));
        Check.Equal(((byte)255, (byte)255, (byte)255, (byte)255), Pixel(pixels, 100, 5, 20));
        // The one that is missing is its `alt` text, in the style's color.
        var box = Ink(pixels, 100, 50)!.Value;
        Check.Equal(((byte)0, (byte)0, (byte)0, (byte)255), Pixel(pixels, 100, box.Right - 5, 25));
    }

    /// <summary>An image that is only alpha is a shape, filled with its token's color.</summary>
    [Test(WindowsOnly = true)]
    public void AMaskTakesItsTokensColor()
    {
        var mask = new MathImage(Enumerable.Repeat((byte)255, 20 * 20).ToArray(), 20, 20, 20, MathImagePixelFormat.Alpha);
        using var layout = new MathLayout(Formula("""<math><mi mathcolor="red"><mglyph src="m" alt="m"/></mi></math>"""), Style(images: _ => mask));
        byte[] pixels = layout.Render(40, 40, 0f, 30f, 1f, White);
        Check.Equal(((byte)0, (byte)0, (byte)255, (byte)255), Pixel(pixels, 40, 10, 20));
    }

    [Test(WindowsOnly = true)]
    public void ARowAloneIsDrawnIntoThePixelsToo()
    {
        using var layout = new MathLayout(Formula("<math><mn>1</mn><mo>+</mo><mn>2</mn><mo>+</mo><mn>3</mn><mo>+</mo><mn>4</mn></math>"), Style(), 100f);
        Check.Equal(2, layout.Rows.Count);
        Check.True(layout.Rows[1].OriginY > 0);
        Check.Throws<ArgumentException>(() => layout.Rows[0].Draw(IntPtr.Zero, 0, 0));
    }

    private const string Several = """<math><mfrac><mn>1</mn><mn>2</mn></mfrac><mo>+</mo><mi><mglyph src="blue" alt="b"/></mi><mo>+</mo><msqrt><mn>3</mn></msqrt><mo>+</mo><mn>4</mn></math>""";

    private static MathLayout SeveralRows()
    {
        var blue = new MathImage(Solid(40, 20, 255, 0, 0), 40, 20, 160, MathImagePixelFormat.PremultipliedBgra, scale: 4f);
        var layout = new MathLayout(Formula(Several), Style(images: _ => blue), 100f);
        Check.True(layout.Rows.Count > 1);
        return layout;
    }

    /// <summary>Away from the pixel grid, so that a row at another place would have other pixels.</summary>
    [Test(WindowsOnly = true)]
    public void AHostsRenderTargetGetsThePixelsOfRender()
    {
        using MathLayout layout = SeveralRows();
        const float x = 10.3f, y = 40.6f, scale = 1.5f;
        byte[] expected = layout.Render(240, 300, x, y, scale, White);
        Check.True(Ink(expected, 240, 300) != null);
        using var target = new RenderTarget(240, 300);
        Check.SequenceEqual(expected, target.Draw(scale, () => layout.Draw(target.Pointer, x, y)));
        Check.SequenceEqual(expected, target.Draw(scale, () => layout.Draw(target.AsUnknown, x, y)));
        Check.SequenceEqual(expected, target.Draw(scale, () =>
        {
            foreach (MathLayout.Row row in layout.Rows) row.Draw(target.Pointer, x + row.OriginX, y + row.OriginY);
        }));
    }

    [Test(WindowsOnly = true)]
    public void WhatIsNoRenderTargetIsRefused()
    {
        using MathLayout layout = SeveralRows();
        using var target = new RenderTarget(60, 60);
        byte[] pixels = target.Draw(1, () =>
        {
            Check.Throws<InvalidCastException>(() => layout.Draw(target.Bitmap, 10, 30));
            Check.Throws<InvalidCastException>(() => layout.Rows[0].Draw(target.Bitmap, 10, 30));
            Check.Throws<ArgumentException>(() => layout.Draw(IntPtr.Zero, 10, 30));
            Check.Throws<ArgumentException>(() => layout.Rows[0].Draw(IntPtr.Zero, 10, 30));
        });
        Check.True(Ink(pixels, 60, 60) == null);
    }
}
