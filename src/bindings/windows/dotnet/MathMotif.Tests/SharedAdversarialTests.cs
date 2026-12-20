using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

public sealed class SharedAdversarialTests
{
    [Test]
    public void SharedAdversarialMarkup()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/ExternalFixtures/layout/shared-adversarial.tsv"));
        Check.Equal(81, lines.Length);
        int layouts = 0, refusals = 0;
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(7, fields.Length);
            string id = fields[0];
            string markup = fields[3] + string.Concat(Enumerable.Repeat(fields[4], int.Parse(fields[6]))) + fields[5];
            string outcome;
            try
            {
                MathMLNode node = fields[1] == "xml" ? Formula(markup) : MathMLNode.ParseLatex(markup);
                Check.Equal(node.AccessibilityDescription, node.AccessibilityDescription, id);
                using var layout = new MathLayout(node, Style());
                Check.True(new[] { layout.Width, layout.Ascent, layout.Descent }.All(value => float.IsFinite(value) && value is >= 0 and <= 50000), id);
                if (OperatingSystem.IsWindows()) layout.Render(64, 64, 8, 24, 1, new MathColor(1, 1, 1, 1));
                layouts++;
                outcome = "layout";
            }
            catch (MathLayoutException.InvalidMarkup) { refusals++; outcome = "invalid"; }
            catch (MathLayoutException.LimitExceeded) { refusals++; outcome = "limit"; }
            catch (MathLayoutException.Unsupported) { refusals++; outcome = "unsupported"; }
            if (fields[2] != "bounded") Check.Equal(fields[2], outcome, id);
        }
        Check.True(layouts >= 12);
        Check.True(refusals >= 12);
        Console.WriteLine($"Shared adversarial fixture: {layouts} layouts, {refusals} typed refusals");
    }
}
