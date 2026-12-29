using System.Text;
using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

/// <summary>
/// <see cref="MathStyle.Links"/>, <see cref="MathLayout.Row.Links"/> and <see cref="MathSource"/>: from what is
/// drawn to its element and its markup.
/// </summary>
public sealed class SourceLinkTests
{
    /// <summary>The core is not handed the <c>annotation</c>, and the second <c>mi</c> keeps its place all the same.</summary>
    private const string Markup =
        "<math><semantics><mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac><annotation>t</annotation></semantics>"
        + "<mi>é𝔸x</mi><mphantom><mi>y</mi></mphantom></math>";

    private static MathStyle Linking(MathLinks links) => Style() with { Links = links };

    /// <summary>What each link's element or text is in the markup, sorted.</summary>
    private static IEnumerable<string> Drawn(MathSource source, string markup, MathLinks links)
    {
        using var layout = new MathLayout(source.Node, Linking(links));
        return layout.Rows.Single().Links.Select(link =>
        {
            Range? range = link.Text is Range text ? source.TextRange(link.Element, text) : source.ElementRange(link.Element);
            return $"{link.Element}:{(range is Range found ? markup[found] : "none")}";
        }).Distinct().Order(StringComparer.Ordinal).ToArray();
    }

    private static IEnumerable<string> Sorted(params string[] values) => values.Order(StringComparer.Ordinal);

    [Test]
    public void AGlyphLeadsToItsCharactersInTheMarkup()
    {
        using MathSource source = MathSource.Parse(Encoding.UTF8.GetBytes(Markup));
        const string fraction = "2:<mfrac><mi>&#xE9;&amp;</mi><mn>2</mn></mfrac>";
        Check.SequenceEqual(Sorted("3:&#xE9;", "3:&amp;", "4:2", fraction, "6:é", "6:𝔸", "6:x"), Drawn(source, Markup, MathLinks.Characters));
        Check.SequenceEqual(Sorted("3:<mi>&#xE9;&amp;</mi>", "4:<mn>2</mn>", fraction, "6:<mi>é𝔸x</mi>"), Drawn(source, Markup, MathLinks.Elements));
        Check.Equal(0, Drawn(source, Markup, MathLinks.Off).Count());
        Check.Equal(Formula(Markup), source.Node);
    }

    [Test]
    public void LatexLeadsToItsCommands()
    {
        const string latex = @"\frac{é𝔸}{\alpha}+\sqrt{x}";
        using MathSource source = MathSource.ParseLatex(latex);
        IEnumerable<string> found = Drawn(source, latex, MathLinks.Characters).Select(link => link[(link.IndexOf(':') + 1)..]);
        Check.SequenceEqual(Sorted("é", "𝔸", @"\alpha", @"\frac{é𝔸}{\alpha}", "+", "x", @"\sqrt{x}"), found.Order(StringComparer.Ordinal));
        Check.Equal(MathMLNode.ParseLatex(latex), source.Node);
    }

    [Test]
    public void EveryElementHasItsBox()
    {
        using var layout = new MathLayout(Formula(Markup), Linking(MathLinks.Elements));
        MathLayout.Row row = layout.Rows.Single();
        // The annotation is not drawn, and nor is what the phantom holds.
        Check.SequenceEqual(new int?[] { 0, 1, 2, 3, 4, 6, 7 }, row.Elements.Select(element => element.Index));
        foreach (MathLayout.Link link in row.Links)
        {
            Check.True(row.Elements.Any(element => element.Index == link.Element
                && System.Drawing.RectangleF.Inflate(element.Frame, 0.01f, 0.01f).Contains(link.Frame)), link.ToString());
        }
        using var plain = new MathLayout(Formula(Markup), Style());
        Check.Equal(0, plain.Rows.Single().Elements.Count);
        using var marked = new MathLayout(Formula("<math><mi id='a'>x</mi></math>"), Style());
        Check.Equal(null, marked.Rows.Single().Elements.Single().Index);
    }

    [Test]
    public void AFaultHasItsPlace()
    {
        MathSourceException unknown = Check.Throws<MathSourceException>(() => MathSource.ParseLatex(@"é𝔸\nothing"));
        Check.Equal(3, unknown.Offset);
        Check.Equal(@"\nothing", ((MathLayoutException.Unsupported)unknown.Error).Element);
        MathSourceException undecoded = Check.Throws<MathSourceException>(
            () => MathSource.Parse("<?xml version='1.0' encoding='none-such'?><math/>"u8));
        Check.Equal(null, undecoded.Offset);
        Check.Equal("encoding", ((MathLayoutException.InvalidMarkup)undecoded.Error).Reason);
    }

    [Test]
    public void WhatIsNoElementHasNoRange()
    {
        MathSource source = MathSource.Parse(Encoding.UTF8.GetBytes(Markup));
        Check.True(source.ElementRange(-1) == null && source.ElementRange(9) == null && source.TextRange(0, 0..1) == null);
        Check.Equal(0..Markup.Length, source.ElementRange(0));
        Check.Throws<ArgumentException>(() => source.TextRange(6, 0..^1));
        source.Dispose();
        source.Dispose();
        Check.Equal("math", source.Node.Name);
        Check.Throws<ObjectDisposedException>(() => source.ElementRange(0));
        Check.Throws<ObjectDisposedException>(() => source.TextRange(6, 0..1));
    }

    /// <summary>More than the core counts of what is not offered: the layout says so, and does not walk it all.</summary>
    [Test]
    public void ATreeWithTooMuchThatIsNotDrawnIsPastABound()
    {
        var wide = new MathMLNode("p");
        for (int level = 0; level < 40; level++) wide = new MathMLNode("p", children: new[] { wide, wide });
        var annotation = new MathMLNode("annotation-xml", children: new[] { wide });
        var root = new MathMLNode("math", children: new[] { new MathMLNode("semantics", children: new[] { new MathMLNode("mi", text: "x"), annotation }) });
        using var layout = new MathLayout(root, Style());
        Check.Equal(1, layout.Rows.Count);
        Check.Equal(MathLimit.Nodes, Check.Throws<MathLayoutException.LimitExceeded>(() => new MathLayout(root, Linking(MathLinks.Elements))).Limit);
    }
}
