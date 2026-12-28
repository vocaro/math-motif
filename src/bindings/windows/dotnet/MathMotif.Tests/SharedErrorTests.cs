using System.Reflection;
using System.Text.RegularExpressions;
using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

/// <summary>
/// Each case of <c>shared-errors.tsv</c> is the exception of its class, so that an app can tell bad markup
/// from a font that cannot be used, a defect in the library and a build without a parser.
/// </summary>
public sealed class SharedErrorTests
{
    private static readonly Type Native = typeof(MathMLNode).Assembly.GetType("MathMotif.Native", throwOnError: true)!;
    private static readonly Type Status = typeof(MathMLNode).Assembly.GetType("MathMotif.MMLStatus", throwOnError: true)!;

    /// <summary>The library's reading of a status that came without a result, and of its detail.</summary>
    private static MathLayoutException Failure(int status, string? detail) =>
        (MathLayoutException)Native.GetMethod("Failure", new[] { Status, typeof(string) })!.Invoke(null, new object?[] { Enum.ToObject(Status, status), detail })!;

    private static string Named(MathLayoutException failure) => failure switch
    {
        MathLayoutException.Unsupported unsupported => $"unsupported {unsupported.Element}",
        MathLayoutException.LimitExceeded exceeded => $"limit {Regex.Replace(exceeded.Limit.ToString(), "(?<!^)[A-Z]", "-$0").ToLowerInvariant()}",
        MathLayoutException.InvalidMarkup invalid => $"invalid {invalid.Reason}",
        MathLayoutException.FontUnavailable => "font -",
        MathLayoutException.Internal => "internal -",
        MathLayoutException.ParserUnavailable missing => $"parser {missing.Format}",
        _ => "other -",
    };

    /// <summary>The input with what the fixture repeats written out: <c>⟦3*ab⟧</c> is <c>ababab</c>.</summary>
    private static string Expanded(string input) =>
        Regex.Replace(input, "⟦([0-9]+)\\*([^⟧]*)⟧", match => string.Concat(Enumerable.Repeat(match.Groups[2].Value, int.Parse(match.Groups[1].Value))));

    [Test]
    public void SharedErrors()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/formulas/shared-errors.tsv"));
        Check.Equal(24, lines.Length);
        var classes = new HashSet<string>();
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(6, fields.Length);
            string id = fields[0], source = fields[1], input = Expanded(fields[2]);
            string outcome = "none -";
            if (source == "status")
            {
                // What the core answers only for a defect, for a font that the library does not hand it and
                // for a parser that this build has.
                outcome = Named(Failure(int.Parse(fields[3]), input == "-" ? null : input));
            }
            else
            {
                try
                {
                    MathMLNode node = source == "latex" ? MathMLNode.ParseLatex(input) : Formula(input);
                    if (source == "layout")
                    {
                        using var layout = new MathLayout(node, Style());
                    }
                }
                catch (MathLayoutException failure)
                {
                    outcome = Named(failure);
                }
            }
            Check.Equal($"{fields[4]} {fields[5]}", outcome, id);
            classes.Add(fields[4]);
        }
        Check.Equal(6, classes.Count);
    }

    [Test]
    public void WhatIsNotTheMarkupsFaultSaysSo()
    {
        // A name that this library has no case for comes from a native library of other sources.
        Check.Equal("internal -", Named(Failure(2, "patience")));
        Check.Equal("internal -", Named(Failure(2, null)));
        Check.Equal("font unavailable", new MathLayoutException.FontUnavailable().Message);
        Check.Equal("internal error", new MathLayoutException.Internal().Message);
        var missing = new MathLayoutException.ParserUnavailable("LaTeX");
        Check.Equal("LaTeX", missing.Format);
        Check.Equal("the library was built without the LaTeX parser", missing.Message);
    }
}
