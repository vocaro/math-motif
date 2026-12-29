using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

/// <summary>Sizes are those the core gives for the same formula and font on a Mac, through its C interface.</summary>
public sealed class LayoutTests
{
    private static readonly MathMLNode Sum = Formula("<math><mn>1</mn><mo>+</mo><mn>2</mn><mo>+</mo><mn>3</mn><mo>+</mo><mn>4</mn></math>");

    [Test]
    public void AFractionHasTheCoresSize()
    {
        using var layout = new MathLayout(Formula("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>"), Style());
        Check.Near(66.09, layout.Width, 0.01);
        Check.Near(20.20, layout.Ascent, 0.01);
        Check.Near(10.20, layout.Descent, 0.01);
        MathLayout.Row row = layout.Rows.Single();
        Check.Equal(0f, row.OriginX);
        Check.Equal(0f, row.OriginY);
        Check.Equal(layout.Width, row.Width);
        Check.Equal(layout.Ascent, row.Ascent);
        Check.Equal(layout.Descent, row.Descent);
        Check.True(layout.AxisHeight > 0);
    }

    [Test]
    public void ARadicalHasTheCoresSize()
    {
        using var layout = new MathLayout(Formula("<math><msqrt><mn>2</mn></msqrt><mo>=</mo><mtext>ab</mtext></math>"), Style());
        Check.Near(105.06, layout.Width, 0.01);
        Check.Near(18.60, layout.Ascent, 0.01);
        Check.Near(4.00, layout.Descent, 0.01);
    }

    [Test]
    public void AFormulaBreaksIntoRowsThatGoDownward()
    {
        using var layout = new MathLayout(Sum, Style(), maximumWidth: 100f);
        Check.Near(93.33, layout.Width, 0.01);
        Check.Near(16.00, layout.Ascent, 0.01);
        Check.Near(27.08, layout.Descent, 0.01);
        Check.Equal(2, layout.Rows.Count);
        Check.Equal(0f, layout.Rows[0].OriginY);
        Check.Near(23.08, layout.Rows[1].OriginY, 0.01);
        Check.Near(68.89, layout.Rows[0].Width, 0.01);
        Check.Near(20, layout.WidestUnbreakableWidth, 25);
        Check.Equal(1, new MathLayout(Sum, Style()).Rows.Count);
    }

    [Test]
    public void TheFirstRowHasItsOwnWidth()
    {
        using var layout = new MathLayout(Sum, Style(), maximumWidth: 100f, firstRowMaximumWidth: 30f);
        Check.True(layout.Rows.Count >= 2);
        Check.True(layout.Rows[0].Width <= 30f, $"{layout.Rows[0].Width}");
        Check.True(layout.Rows[1].Width > 30f);
    }

    [Test]
    public void ARowHasTheBoxesOfItsMarkedElements()
    {
        using var layout = new MathLayout(Formula(
            """<math><mn id="a">1</mn><mo href="#plus" linebreak="newline" linebreakstyle="duplicate">+</mo>""" +
            """<mrow id="row"><mn>2</mn><mo>+</mo><mfrac id="half" href="half"><mn>3</mn><mn>4</mn></mfrac></mrow>""" +
            """<mphantom><mn id="hidden">5</mn></mphantom></math>"""), Style());
        // The id, the link and the box of an element, from its left and top edges.
        static void Placed(MathLayout.Element element, string? id, string? href, double x, double y, double width, double height)
        {
            Check.Equal(id, element.Id);
            Check.Equal(href, element.Href);
            Check.Near(x, element.Frame.X, 0.01);
            Check.Near(y, element.Frame.Y, 0.01);
            Check.Near(width, element.Frame.Width, 0.01);
            Check.Near(height, element.Frame.Height, 0.01);
        }
        Check.Equal(2, layout.Rows.Count);
        // The operator that breaks the line ends the first row and starts the second.
        IReadOnlyList<MathLayout.Element> first = layout.Rows[0].Elements;
        Check.Equal(2, first.Count);
        Placed(first[0], "a", null, 0, -16, 20, 20);
        Placed(first[1], null, "#plus", 24.44, -16, 20, 20);
        // What is not drawn, as in an `mphantom`, has no box.
        IReadOnlyList<MathLayout.Element> second = layout.Rows[1].Elements;
        Check.Equal(3, second.Count);
        Placed(second[0], null, "#plus", 0, -16, 20, 20);
        Placed(second[1], "row", null, 24.44, -20.20, 66.09, 30.40);
        Placed(second[2], "half", "half", 73.33, -20.20, 17.20, 30.40);
        using var plain = new MathLayout(Sum, Style());
        Check.Equal(0, plain.Rows.Single().Elements.Count);
        // The elements are the row's own, and outlast the layout.
        layout.Dispose();
        Check.Equal("a", first[0].Id);
    }

    [Test]
    public void DisplayStyleIsTheStyles()
    {
        MathMLNode fraction = Formula("<math><mfrac><mn>2</mn><mn>3</mn></mfrac></math>");
        using var inline = new MathLayout(fraction, Style());
        using var display = new MathLayout(fraction, Style(isDisplay: true));
        Check.True(display.Ascent + display.Descent > inline.Ascent + inline.Descent);
        using var block = new MathLayout(Formula("""<math display="block"><mfrac><mn>2</mn><mn>3</mn></mfrac></math>"""), Style());
        Check.Equal(display.Ascent, block.Ascent);
    }

    [Test]
    public void WhatIsNotLaidOutIsRefusedByName()
    {
        Check.Equal("foo", Check.Throws<MathLayoutException.Unsupported>(() => new MathLayout(Formula("<math><foo/></math>"), Style())).Element);
        Check.Throws<MathLayoutException.InvalidMarkup>(() => new MathLayout(Formula("<math><mfrac><mn>1</mn></mfrac></math>"), Style()));
    }

    [Test]
    public void ATreeOfAHostsIsBounded()
    {
        var deep = new MathMLNode("mn", text: "1");
        for (int level = 0; level < 5_000; level++) deep = new MathMLNode("mrow", children: new[] { deep });
        Check.Equal(MathLimit.Depth, Check.Throws<MathLayoutException.LimitExceeded>(() => new MathLayout(deep, Style())).Limit);
        // One list of children under many parents is in memory once, and the core has each element apart.
        var wide = new MathMLNode("mn", text: "1");
        for (int level = 0; level < 20; level++) wide = new MathMLNode("mrow", children: new[] { wide, wide });
        Check.Equal(MathLimit.Nodes, Check.Throws<MathLayoutException.LimitExceeded>(() => new MathLayout(wide, Style())).Limit);
    }

    [Test]
    public void ATreeOfAHostsIsLaidOutAsAParsedOne()
    {
        var built = new MathMLNode(
            "math",
            children: new[]
            {
                new MathMLNode("mn", text: "1"),
                new MathMLNode("mo", text: "+"),
                new MathMLNode(
                    "mfrac", new Dictionary<string, string> { ["linethickness"] = "2" },
                    new[] { new MathMLNode("mn", text: "2"), new MathMLNode("mn", text: "3") }),
            });
        MathMLNode parsed = Formula("""<math><mn>1</mn><mo>+</mo><mfrac linethickness="2"><mn>2</mn><mn>3</mn></mfrac></math>""");
        Check.Equal(parsed, built);
        Check.Near(new MathLayout(parsed, Style()).Descent, new MathLayout(built, Style()).Descent, 0);
        Check.True(new MathLayout(built, Style()).Descent > 10.25f);
    }

    [Test]
    public void LayoutsAreMadeOnManyThreadsAtOnce()
    {
        MathMLNode formula = Formula("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mi>α</mi></mfrac></math>");
        float expected = new MathLayout(formula, Style()).Width;
        var widths = new System.Collections.Concurrent.ConcurrentBag<float>();
        var threads = Enumerable.Range(0, 8).Select(_ => new Thread(() =>
        {
            for (int count = 0; count < 50; count++) widths.Add(new MathLayout(formula, Style()).Width);
        })).ToList();
        threads.ForEach(thread => thread.Start());
        threads.ForEach(thread => thread.Join());
        Check.Equal(400, widths.Count);
        Check.True(widths.All(width => width == expected));
    }

    [Test]
    public void ATokenWithPastTheBasicPlaneTextAndAMarkIsLaidOut()
    {
        var token = new MathMLNode(
            "mn", children: new[] { new MathMLNode("malignmark", tokenTextOffset: 2) }, text: "𝟏2");
        var math = new MathMLNode("math", children: new[] { token });
        using var layout = new MathLayout(math, Style());
        Check.True(layout.Width > 0);
    }

    [Test]
    public void AVariableFontHasTheAxisItWasMadeWith()
    {
        string file = Fixture("tests/fixtures/fonts/MathMLVariationTest.ttf");
        MathMLNode formula = Formula("<math><mn>1</mn></math>");
        MathStyle Weighted(float weight) => Style() with { FontFile = file, FontVariations = new Dictionary<uint, float> { [0x77676874] = weight } };
        Check.Near(4.0, new MathLayout(formula, Weighted(400)).AxisHeight, 0.01);
        Check.Near(12.0, new MathLayout(formula, Weighted(900)).AxisHeight, 0.01);
    }

    [Test]
    public void AFontThatIsNotThereIsRefused()
    {
        Check.Throws<MathLayoutException.FontUnavailable>(() =>
            new MathLayout(Formula("<math><mn>1</mn></math>"), Style() with { FontFile = Fixture("no-such-font.ttf") }));
        Check.Throws<MathLayoutException.FontUnavailable>(() =>
            new MathLayout(Formula("<math><mn>1</mn></math>"), Style() with { FontFile = Fixture("src/Cargo.toml") }));
        // A face that the file does not have.
        Check.Throws<MathLayoutException.FontUnavailable>(() =>
            new MathLayout(Formula("<math><mn>1</mn></math>"), Style() with { FontFaceIndex = 7 }));
    }

    /// <summary>Only DirectWrite finds an installed font. Without it a style that names no file is as one whose font is not there.</summary>
    [Test]
    public void WithoutWindowsAStyleNeedsAFontFile()
    {
        if (OperatingSystem.IsWindows()) return;
        MathMLNode formula = Formula("<math><mn>1</mn></math>");
        Check.Throws<MathLayoutException.FontUnavailable>(() => new MathLayout(formula, new MathStyle(20f)));
        Check.Throws<MathLayoutException.FontUnavailable>(() => new MathLayout(formula, new MathStyle(20f) { FontName = "CambriaMath" }));
    }

    [Test]
    public void DrawingNeedsWindows()
    {
        if (OperatingSystem.IsWindows()) return;
        using var layout = new MathLayout(Formula("<math><mn>1</mn></math>"), Style());
        Check.Throws<PlatformNotSupportedException>(() => layout.Rows[0].Draw(IntPtr.Zero, 0, 0));
        Check.Throws<PlatformNotSupportedException>(() => layout.Render(10, 10, 0, 0, 1, MathColor.Black));
    }

    [Test]
    public void ADisposedLayoutIsNotDrawn()
    {
        var layout = new MathLayout(Formula("<math><mn>1</mn></math>"), Style());
        MathLayout.Row row = layout.Rows[0];
        layout.Dispose();
        Check.Throws<ObjectDisposedException>(() => row.Draw(IntPtr.Zero, 0, 0));
    }

    [Test]
    public void AnImageHasTheSizeItIsGiven()
    {
        var pixels = new byte[40 * 20 * 4];
        MathImage Image(float scale) => new(pixels, 40, 20, 160, MathImagePixelFormat.PremultipliedBgra, scale);
        Check.Equal(new System.Drawing.SizeF(40, 20), Image(1).LogicalSize);
        Check.Equal(new System.Drawing.SizeF(20, 10), Image(2).LogicalSize);
        Check.Equal(new System.Drawing.SizeF(40, 20), Image(0).LogicalSize);
        Check.Equal(new System.Drawing.SizeF(40, 20), Image(float.NaN).LogicalSize);
        MathImage Sized(float width, float height) => new(pixels, 40, 20, 160, MathImagePixelFormat.PremultipliedBgra, new System.Drawing.SizeF(width, height));
        Check.Equal(new System.Drawing.SizeF(12, 18), Sized(12, 18).LogicalSize);
        Check.Equal(new System.Drawing.SizeF(40, 20), Sized(0, 18).LogicalSize);
        var measured = new MathImage(pixels, 40, 20, 160, MathImagePixelFormat.PremultipliedBgra, 2f, MathImageStretchDirection.Horizontal, italicCorrection: 3f, topAccentAttachment: 30f);
        Check.Equal<float?>(3f, measured.ItalicCorrection);
        Check.Equal<float?>(null, measured.TopAccentAttachment);
        Check.Throws<ArgumentException>(() => new MathImage(new byte[10], 40, 20, 160, MathImagePixelFormat.PremultipliedBgra));
        Check.Throws<ArgumentOutOfRangeException>(() => new MathImage(pixels, 40, 20, 100, MathImagePixelFormat.PremultipliedBgra));
    }

    [Test]
    public void AProviderIsAskedOncePerSourceBeforeLayout()
    {
        var asked = new List<string>();
        var picture = new MathImage(new byte[40 * 20 * 4], 40, 20, 160, MathImagePixelFormat.PremultipliedBgra, scale: 4f);
        MathImageProvider provider = source =>
        {
            asked.Add(source);
            return source == "blue" ? picture : null;
        };
        const string markup = """<math><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="blue" alt="b"/></mi><mi><mglyph src="none" alt="1"/></mi></math>""";
        using var layout = new MathLayout(Formula(markup), Style(images: provider));
        Check.SequenceEqual(new[] { "blue", "none" }, asked);
        // The first two are 10 wide, the last is its `alt` text in a square of Ahem.
        Check.Near(40, layout.Width, 0.01);
        Check.Near(60, new MathLayout(Formula(markup), Style()).Width, 0.01);
    }

    [Test]
    public void AnImageProviderThatThrowsEndsTheLayoutWithItsException()
    {
        var thrown = new System.IO.IOException("no image");
        int calls = 0;
        MathImageProvider provider = _ =>
        {
            calls++;
            throw thrown;
        };
        MathMLNode formula = Formula("<math><mi><mglyph src='a' alt='a'/></mi><mi><mglyph src='b' alt='b'/></mi></math>");
        Check.True(ReferenceEquals(thrown, Check.Throws<System.IO.IOException>(() => new MathLayout(formula, Style(images: provider)).Dispose())));
        Check.Equal(1, calls);
    }
}
