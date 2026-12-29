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
    public void TextPastTheBasicPlaneCrossesWhole()
    {
        const string text = "𝑥 ≠ 😀 שלום";
        // A tree that a host builds, and the same from markup.
        var built = new MathMLNode("math", children: new[] { new MathMLNode("mtext", text: text) });
        Check.Equal(text, MathMLNode.Parse(Encoding.UTF8.GetBytes($"<math><mtext>{text}</mtext></math>")).Children.Single().Text);
        Check.True(new MathLayout(built, Style()).Width > 0);
    }

    /// <summary>By Windows, and elsewhere by the core's tables, which scripts/build-windows.sh selects there.</summary>
    [Test]
    public void LegacyEncodingsAreDecoded()
    {
        byte[] latin = Encoding.Latin1.GetBytes("""<?xml version="1.0" encoding="ISO-8859-1"?><math><mtext>é×</mtext></math>""");
        Check.Equal("é×", MathMLNode.Parse(latin).Children.Single().Text);
        byte[] japanese = Encoding.GetEncoding("Shift_JIS").GetBytes("""<?xml version="1.0" encoding="Shift_JIS"?><math><mtext>数学</mtext></math>""");
        Check.Equal("数学", MathMLNode.Parse(japanese).Children.Single().Text);
    }

    /// <summary>The bytes of a field of a shared case, where `%` and two hexadecimal digits are one byte.</summary>
    private static byte[] Unescaped(string field)
    {
        byte[] escaped = Encoding.UTF8.GetBytes(field);
        var bytes = new List<byte>();
        for (int index = 0; index < escaped.Length; index++)
        {
            if (escaped[index] == (byte)'%')
            {
                bytes.Add(Convert.ToByte(Encoding.ASCII.GetString(escaped, index + 1, 2), 16));
                index += 2;
            }
            else
            {
                bytes.Add(escaped[index]);
            }
        }
        return bytes.ToArray();
    }

    /// <summary>
    /// A tree on one line, as `shared-parser.tsv` has it: a name, attributes by name, text, where a mark
    /// stands as the text before it, and children.
    /// </summary>
    private static string Described(MathMLNode node, string parent = "")
    {
        string line = node.Name;
        if (node.Attributes.Count > 0)
        {
            line += "[" + string.Join(" ", node.Attributes.OrderBy(pair => pair.Key, StringComparer.Ordinal).Select(pair => $"{pair.Key}=\"{pair.Value}\"")) + "]";
        }
        if (node.Text.Length > 0) line += $"\"{node.Text}\"";
        if (node.TokenTextOffset is int offset) line += $"@\"{parent[..offset]}\"";
        if (node.Children.Count > 0) line += "(" + string.Join(" ", node.Children.Select(child => Described(child, node.Text))) + ")";
        return line;
    }

    /// <summary>The cases that every binding runs: the same tree, or the same refusal for the same reason.</summary>
    [Test]
    public void SharedDocuments()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/formulas/shared-parser.tsv"));
        Check.Equal(59, lines.Length);
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(4, fields.Length);
            string outcome;
            try
            {
                outcome = "tree " + Described(MathMLNode.Parse(Unescaped(fields[2])));
            }
            catch (MathLayoutException.InvalidMarkup refusal)
            {
                outcome = "invalid " + refusal.Reason;
            }
            catch (MathLayoutException.LimitExceeded)
            {
                outcome = "limit -";
            }
            Check.Equal(fields[1] + " " + Encoding.UTF8.GetString(Unescaped(fields[3])), outcome, fields[0]);
        }
    }

    /// <summary>The cases that every binding runs: the core reads the declaration, so each gives the same answer.</summary>
    [Test]
    public void SharedEncodingDeclarations()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/formulas/shared-encodings.tsv"));
        Check.Equal(27, lines.Length);
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(4, fields.Length);
            string id = fields[0];
            string outcome;
            try
            {
                outcome = "text " + MathMLNode.Parse(Unescaped(fields[2])).Children.First().Text;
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
