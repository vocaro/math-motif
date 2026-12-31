using System.Globalization;
using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

/// <summary><see cref="MathLayout.ElementsAt"/>, with the cases that every package's tests share.</summary>
public sealed class ElementsAtPointTests
{
    private static float Number(string text) => float.Parse(text, CultureInfo.InvariantCulture);

    /// <summary>What the file calls an element: its <c>id</c>, or its index.</summary>
    private static string Name(MathLayout.Element element) => element.Id ?? $"#{element.Index}";

    private static MathStyle Ahem(MathLinks links) => Style() with { FontFile = Fixture("tests/fixtures/fonts/Ahem.ttf"), Links = links };

    [Test]
    public void InsertionLines()
    {
        using var layout = new MathLayout(Formula("<math><mn>123</mn></math>"), Ahem(MathLinks.Characters));
        Check.Equal(4, layout.Carets.Count);
        Check.Equal(1, layout.Carets[1].Offset);
        Check.Equal(1, layout.NearestCaret(17, 90, true, 7, 90) ?? -1);
        Check.Equal(60f, layout.SelectionRects(3, 0)[0].Width);
    }

    [Test]
    public void SharedCases()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/formulas/shared-elements-at-point.tsv"));
        Check.Equal(42, lines.Length);
        // Where the formula is drawn: no result depends on it.
        const float originX = 7, originY = 90;
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(7, fields.Length);
            string id = fields[0];
            using var layout = new MathLayout(Formula(fields[2]), Ahem(fields[1] == "off" ? MathLinks.Off : MathLinks.Elements));
            float[] place = fields[4].Split(',').Select(Number).ToArray();
            float x = originX + place[0], y = originY + place[1];
            if (fields[3] != "-")
            {
                string[] anchor = fields[3].Split(':');
                MathLayout.Row row = layout.Rows[int.Parse(anchor[0], CultureInfo.InvariantCulture)];
                System.Drawing.RectangleF frame = row.Elements.First(element => Name(element) == anchor[1]).Frame;
                x = originX + row.OriginX + frame.X + place[0] * frame.Width;
                y = originY + row.OriginY + frame.Y + place[1] * frame.Height;
            }
            IReadOnlyList<MathLayout.FoundElement> found = layout.ElementsAt(x, y, Number(fields[5]), originX, originY);
            string[] expected = fields[6] == "-" ? Array.Empty<string>() : fields[6].Split(' ');
            Check.Equal(string.Join(" ", expected.Select(entry => entry[..entry.LastIndexOf(':')])),
                string.Join(" ", found.Select(element => $"{element.Row}:{Name(element.Element)}")), id);
            foreach (var (reference, element) in expected.Zip(found))
            {
                Check.Near(Number(reference[(reference.LastIndexOf(':') + 1)..]), element.Distance, 0.01, id);
                Check.True(layout.Rows[element.Row].Elements.Contains(element.Element), id);
            }
        }
    }

    [Test]
    public void ADisposedLayoutIsNotLookedUpIn()
    {
        var layout = new MathLayout(Formula("<math><mn id='a'>1</mn></math>"), Ahem(MathLinks.Off));
        Check.Equal("a", layout.ElementsAt(10, -5).Single().Element.Id);
        Check.Equal(0, layout.ElementsAt(10, 5).Count);
        layout.Dispose();
        Check.Throws<ObjectDisposedException>(() => layout.ElementsAt(10, -5));
    }
}
