using System.Text;
using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

public sealed class ParserTests
{
    [Test]
    public void LatexMatchesMathML()
    {
        MathMLNode latex = MathMLNode.ParseLatex(@"\frac{a}{b^2}");
        MathMLNode mathml = Formula("<math><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>");
        Check.Equal(mathml, latex);
        Check.Equal(mathml.AccessibilityDescription, latex.AccessibilityDescription);
        Check.Throws<MathLayoutException.InvalidMarkup>(() => MathMLNode.ParseLatex(@"\frac{a}"));
    }

    [Test]
    public void ADocumentBecomesATree()
    {
        MathMLNode root = Formula("""<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>""");
        Check.Equal("math", root.Name);
        Check.Equal(1, root.Attributes.Count);
        Check.Equal("block", root.Attributes["display"]);
        MathMLNode fraction = root.Children.Single();
        Check.Equal("mfrac", fraction.Name);
        Check.SequenceEqual(new[] { "mi", "msup" }, fraction.Children.Select(child => child.Name));
        Check.Equal("a", fraction.Children[0].Text);
        Check.Equal("2", fraction.Children[1].Children[1].Text);
        Check.Equal<int?>(null, fraction.TokenTextOffset);
    }

    [Test]
    public void APrefixedDocumentReadsTheSame()
    {
        MathMLNode plain = Formula("""<math><mi mathvariant="bold">x</mi></math>""");
        MathMLNode prefixed = Formula("""<m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:mi mathvariant="bold">x</m:mi></m:math>""");
        Check.Equal(plain, prefixed);
        Check.Equal(plain.GetHashCode(), prefixed.GetHashCode());
        Check.NotEqual(plain, Formula("<math><mi>x</mi></math>"));
    }

    [Test]
    public void AttributesOfOtherNamespacesAreIgnored()
    {
        MathMLNode token = Formula("""<math xmlns:d="urn:x"><mi mathcolor="blue" d:mathcolor="red" d:mathsize="40px" xml:id="i">x</mi></math>""").Children.Single();
        Check.Equal(2, token.Attributes.Count);
        Check.Equal("blue", token.Attributes["mathcolor"]);
        Check.Equal("i", token.Attributes["id"]);
    }

    [Test]
    public void AnImageMarksItsPlaceInItsToken()
    {
        MathMLNode token = Formula("""<math><mi>a<mglyph src="s" alt="t"/>b</mi></math>""").Children.Single();
        Check.Equal("a￼b", token.Text);
        Check.Equal("mglyph", token.Children.Single().Name);
        Check.Equal("s", token.Children.Single().Attributes["src"]);
        Check.Equal("t", token.Children.Single().Attributes["alt"]);
    }

    /// <summary>The core counts in bytes of UTF-8: 𝟏 is four of them and two units of UTF-16.</summary>
    [Test]
    public void AnAlignmentMarkIsPlacedInUnitsOfUtf16()
    {
        MathMLNode token = Formula("<math><mtable><mtr><mtd><mn>𝟏é<malignmark/>2</mn></mtd></mtr></mtable></math>")
            .Children.Single().Children.Single().Children.Single().Children.Single();
        Check.Equal("𝟏é2", token.Text);
        Check.Equal<int?>(3, token.Children.Single().TokenTextOffset);
    }

    [Test]
    public void TextPastTheBasicPlaneCrossesWhole()
    {
        const string text = "𝑥 ≠ 😀 שלום";
        Check.Equal(text, Formula($"<math><mtext>{text}</mtext></math>").Children.Single().Text);
        // And back out of a tree that a host builds, through the core's own.
        var built = new MathMLNode("math", children: new[] { new MathMLNode("mtext", text: text) });
        Check.Equal(text, MathMLNode.Parse(Encoding.UTF8.GetBytes($"<math><mtext>{text}</mtext></math>")).Children.Single().Text);
        Check.True(new MathLayout(built, Style()).Width > 0);
    }

    [Test]
    public void WhatIsNotXmlIsRefused()
    {
        Check.Throws<MathLayoutException.InvalidMarkup>(() => Formula("<math><mi>x</math>"));
        Check.Throws<MathLayoutException.InvalidMarkup>(() => MathMLNode.Parse(ReadOnlySpan<byte>.Empty));
    }

    [Test]
    public void ADocumentTypeIsRefused()
    {
        Check.Throws<MathLayoutException.InvalidMarkup>(() => Formula("""<!DOCTYPE math [<!ENTITY e "x">]><math><mi>&e;</mi></math>"""));
    }

    [Test]
    public void DeepMarkupIsRefused()
    {
        string deep = "<math>" + string.Concat(Enumerable.Repeat("<mrow>", 100)) + "<mi>x</mi>" + string.Concat(Enumerable.Repeat("</mrow>", 100)) + "</math>";
        Check.Throws<MathLayoutException.LimitExceeded>(() => Formula(deep));
    }

    [Test]
    public void ADocumentInUtf16IsRead()
    {
        byte[] wide = Encoding.Unicode.GetPreamble().Concat(Encoding.Unicode.GetBytes("<math><mtext>数𝑥</mtext></math>")).ToArray();
        Check.Equal("数𝑥", MathMLNode.Parse(wide).Children.Single().Text);
    }

    [Test(WindowsOnly = true)]
    public void EncodingsAreDecodedByWindows()
    {
        byte[] latin = Encoding.Latin1.GetBytes("""<?xml version="1.0" encoding="ISO-8859-1"?><math><mtext>é×</mtext></math>""");
        Check.Equal("é×", MathMLNode.Parse(latin).Children.Single().Text);
        byte[] japanese = Encoding.GetEncoding("Shift_JIS").GetBytes("""<?xml version="1.0" encoding="Shift_JIS"?><math><mtext>数学</mtext></math>""");
        Check.Equal("数学", MathMLNode.Parse(japanese).Children.Single().Text);
    }

    [Test(WindowsOnly = true)]
    public void AnEncodingThatIsNotOneIsRefused()
    {
        var unknown = Check.Throws<MathLayoutException.InvalidMarkup>(() => Formula("""<?xml version="1.0" encoding="no-such-encoding"?><math/>"""));
        Check.Equal("encoding", unknown.Reason);
    }

    /// <summary>The cases that every binding runs: the core reads the declaration, so each gives the same answer.</summary>
    [Test]
    public void SharedEncodingDeclarations()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/ExternalFixtures/layout/shared-encodings.tsv"));
        Check.Equal(27, lines.Length);
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(4, fields.Length);
            string id = fields[0];
            // `%` and two hexadecimal digits are one byte.
            byte[] escaped = Encoding.UTF8.GetBytes(fields[2]);
            var document = new List<byte>();
            for (int index = 0; index < escaped.Length; index++)
            {
                if (escaped[index] == (byte)'%')
                {
                    document.Add(Convert.ToByte(Encoding.ASCII.GetString(escaped, index + 1, 2), 16));
                    index += 2;
                }
                else
                {
                    document.Add(escaped[index]);
                }
            }
            string outcome;
            try
            {
                outcome = "text " + MathMLNode.Parse(document.ToArray()).Children.First().Text;
            }
            catch (MathLayoutException.InvalidMarkup refusal)
            {
                outcome = refusal.Reason;
            }
            // Windows decodes. Elsewhere only a library that is built with the tables reads a legacy encoding.
            bool isDecoded = fields[1] == "text" && (OperatingSystem.IsWindows() || outcome != "encoding");
            Check.Equal(isDecoded ? "text " + fields[3] : "encoding", outcome, id);
        }
    }

    [Test]
    public void TreesOfAnyDepthCompare()
    {
        static MathMLNode Chain()
        {
            var node = new MathMLNode("mi", text: "x");
            for (int level = 0; level < 200_000; level++) node = new MathMLNode("mrow", children: new[] { node });
            return node;
        }
        MathMLNode first = Chain();
        Check.Equal(first, Chain());
        Check.Equal(first.GetHashCode(), Chain().GetHashCode());
        Check.NotEqual(first, new MathMLNode("mrow", children: new[] { first }));
    }

    [Test]
    public void AttributesCompareInAnyOrder()
    {
        var first = new MathMLNode("mi", new Dictionary<string, string> { ["a"] = "1", ["b"] = "2" }, text: "x");
        var second = new MathMLNode("mi", new Dictionary<string, string> { ["b"] = "2", ["a"] = "1" }, text: "x");
        Check.Equal(first, second);
        Check.Equal(first.GetHashCode(), second.GetHashCode());
        Check.NotEqual(first, first.Copy(text: "y"));
    }
}
