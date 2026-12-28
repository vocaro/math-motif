using System.Runtime.InteropServices;
using MathMotif;

namespace MathMotif.Tests;

public class OwnershipTests
{
    [Test]
    public void NodeCollectionsAndCopiesAreIndependent()
    {
        var attributes = new Dictionary<string, string> { ["mathcolor"] = "red" };
        var children = new List<MathMLNode> { new("mi", text: "x") };
        var node = new MathMLNode("math", attributes, children, tokenTextOffset: 1);
        var copy = node.Copy();
        int hash = node.GetHashCode();
        attributes["mathcolor"] = "blue";
        children.Clear();
        Check.Equal("red", node.Attributes["mathcolor"]);
        Check.Equal("x", node.Children[0].Text);
        Check.Equal(hash, node.GetHashCode());
        Check.Equal(copy, node);
        Check.Equal<int?>(1, copy.TokenTextOffset);
        Check.Equal<int?>(null, copy.WithTokenTextOffset(null).TokenTextOffset);
        Check.Throws<NotSupportedException>(() => ((IDictionary<string, string>)node.Attributes).Clear());
        Check.Throws<NotSupportedException>(() => ((IList<MathMLNode>)node.Children).Clear());
    }

    [Test]
    public void StyleAndImageOwnSnapshots()
    {
        var variations = new Dictionary<uint, float> { [0x77676874] = 500 };
        var style = Support.Style() with { FontVariations = variations };
        var equal = Support.Style() with { FontVariations = new Dictionary<uint, float>(variations) };
        Check.Equal(style, equal);
        Check.Equal(style.GetHashCode(), equal.GetHashCode());
        variations.Clear();
        Check.Equal(500f, style.FontVariations![0x77676874]);
        Check.Throws<NotSupportedException>(() => ((IDictionary<uint, float>)style.FontVariations).Clear());
        byte[] pixels = { 255, 0, 0, 255 };
        var image = new MathImage(pixels, 2, 2, 2, MathImagePixelFormat.Alpha);
        Array.Clear(pixels);
        Check.SequenceEqual(new byte[] { 255, 0, 0, 255 }, image.Pixels.ToArray());
        Check.True(MemoryMarshal.TryGetArray(image.Pixels, out ArraySegment<byte> copy));
        copy.Array![copy.Offset] = 0;
        Check.Equal((byte)255, image.Pixels.Span[0]);
    }

    [Test]
    public void RowsAndMetricsRemainReadableAfterDisposal()
    {
        var layout = new MathLayout(Support.Formula("<math><mi>x</mi></math>"), Support.Style());
        MathLayout.Row row = layout.Rows[0];
        Check.Throws<NotSupportedException>(() => ((IList<MathLayout.Row>)layout.Rows).Clear());
        layout.Dispose();
        layout.Dispose();
        Check.Equal(layout.Width, row.Width);
        Check.Throws<ObjectDisposedException>(() => layout.Draw(IntPtr.Zero, 0, 0));
        Check.Throws<ObjectDisposedException>(() => row.Draw(IntPtr.Zero, 0, 0));
        Check.Throws<ObjectDisposedException>(() => layout.Render(10, 10, 0, 0, 1, MathColor.White));
    }

    [Test]
    public void AFontFileIsReadAgainAfterTheCacheIsEmptied()
    {
        string file = Path.Combine(Path.GetTempPath(), $"math-motif-{Guid.NewGuid()}.ttf");
        MathMLNode formula = Support.Formula("<math><mn>1</mn></math>");
        // A setting that is no number is as none, and does not have the font read each time.
        MathStyle style = Support.Style() with { FontFile = file, FontVariations = new Dictionary<uint, float> { [0x77676874] = float.NaN } };
        float Width()
        {
            using var layout = new MathLayout(formula, style);
            return layout.Width;
        }
        File.Copy(Support.Ahem, file);
        using (var before = new MathLayout(formula, style))
        {
            Check.Near(20, before.Width, 0.01);
            // The layout does not keep the file open.
            File.Delete(file);
            Check.True(!File.Exists(file));
            Check.Near(20, Width(), 0.01);
            MathLayout.EmptyFontCache();
            Check.Throws<MathLayoutException.FontUnavailable>(() => Width());
            File.Copy(Support.Fixture("tests/fixtures/fonts/MathMLVariationTest.ttf"), file);
            Check.True(Math.Abs(Width() - 20) > 1);
            if (OperatingSystem.IsWindows()) Check.Equal((byte)0, before.Render(60, 60, 10, 30, 1, MathColor.White)[4 * (24 * 60 + 20)]);
        }
        MathLayout.EmptyFontCache();
        File.Delete(file);
    }

    [Test]
    public void TheFontCacheIsEmptiedWhileOthersLayOut()
    {
        MathMLNode formula = Support.Formula("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mi>x</mi></mfrac></math>");
        using var first = new MathLayout(formula, Support.Style());
        Parallel.For(0, 200, index =>
        {
            if (index % 4 == 0) MathLayout.EmptyFontCache();
            using var layout = new MathLayout(formula, Support.Style());
            Check.Equal(first.Width, layout.Width);
        });
    }

    [Test(WindowsOnly = true)]
    public void ImagesAndFontsSurviveIndependentRepeatedDrawing()
    {
        byte[] pixels = Enumerable.Repeat((byte)255, 16).ToArray();
        var image = new MathImage(pixels, 4, 4, 4, MathImagePixelFormat.Alpha);
        MathMLNode node = Support.Formula("<math><mi>x</mi><mi><mglyph src='a'/></mi></math>");
        using var layout = new MathLayout(node, Support.Style(images: _ => image));
        byte[] Render() => layout.Render(100, 80, 10, 40, 1, MathColor.White);
        byte[] expected = Render();
        Array.Clear(pixels);
        Parallel.For(0, 4, _ =>
        {
            Check.SequenceEqual(expected, Render());
            Check.Equal(node.AccessibilityDescription, node.Copy().AccessibilityDescription);
        });
    }
}
