using System.Globalization;
using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

/// <summary>The words that a <c>piecewise</c> is drawn with, by the cases that the core and every binding run.</summary>
public sealed class SharedLanguageTests
{
    [Test]
    public void SharedLanguages()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/formulas/shared-languages.tsv"));
        Check.Equal(28, lines.Length);
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(4, fields.Length);
            using var drawn = new MathLayout(Formula(fields[2]), Style() with { Locale = fields[1] == "-" ? null : new CultureInfo(fields[1]) });
            using var expected = new MathLayout(Formula(fields[3]), Style());
            Check.Near(expected.Width, drawn.Width, 0.01, fields[0]);
            Check.Near(expected.Ascent, drawn.Ascent, 0.01, fields[0]);
            Check.Near(expected.Descent, drawn.Descent, 0.01, fields[0]);
        }
    }
}
