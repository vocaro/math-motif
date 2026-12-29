using System.Globalization;
using System.Text.Json;
using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

public sealed class SpeechTests
{
    [Test]
    public void AFormulaIsReadInEnglish()
    {
        Check.Equal("x squared plus 1", Formula("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></math>").AccessibilityDescription);
        Check.Equal("1 plus 2 over 3", Formula("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>").AccessibilityDescription);
    }

    [Test]
    public void ALocaleSelectsItsVocabulary()
    {
        MathMLNode formula = Formula("<math><mo>(</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn><mo>)</mo></math>");
        Check.Equal(new MathReading("parenthèse ouvrante x au carré plus 1 parenthèse fermante", "fr"), formula.GetAccessibilityDescription(new CultureInfo("fr-FR")));
        Check.Equal("de", formula.GetAccessibilityDescription(new CultureInfo("de")).Language);
        Check.Equal(new MathReading("open round bracket x squared plus 1 close round bracket", "en-GB"), formula.GetAccessibilityDescription(new CultureInfo("en-GB")));
        Check.Equal(new MathReading("open paren x squared plus 1 close paren", "en"), formula.GetAccessibilityDescription(new CultureInfo("ja-JP")));
        Check.Equal("en", formula.GetAccessibilityDescription(CultureInfo.InvariantCulture).Language);
    }

    [Test]
    public void ABlankHasItsPlaceAndTheWordsOfTheApp()
    {
        static string Blank(string id) => $"<mpadded id='{id}' width='2em' height='1em' depth='0.25em'><mi/></mpadded>";
        MathMLNode formula = Formula($"<math><mn>3</mn><mo>+</mo>{Blank("a")}<mo>=</mo>{Blank("b")}</math>");
        Check.Equal("3 plus blank equals blank", formula.AccessibilityDescription);
        var words = new Dictionary<string, string> { ["a"] = "première réponse", ["b"] = "", ["c"] = "none" };
        Check.Equal("3 plus première réponse equals blank", formula.GetAccessibilityDescription("en", blanks: words).Text);
        Check.Equal("3 plus première réponse equals blank", formula.GetAccessibilityDescription(new CultureInfo("en"), blanks: words).Text);
        using var layout = new MathLayout(formula, Style());
        MathLayout.Element[] elements = layout.Rows.Single().Elements.ToArray();
        Check.SequenceEqual(new[] { "a", "b" }, elements.Select(element => element.Id));
        foreach (MathLayout.Element element in elements)
        {
            Check.True(Math.Abs(element.Frame.Top + 20) < 0.01 && Math.Abs(element.Frame.Width - 40) < 0.01 && Math.Abs(element.Frame.Height - 25) < 0.01, element.ToString());
        }
    }

    [Test]
    public void TheBuiltInLanguagesAreListed()
    {
        Check.SequenceEqual(new[] { "en", "fr", "de", "es", "it" }, MathReading.Languages);
        Check.True(new HashSet<string> { "en", "fr", "de", "es", "it", "en-GB" }.SetEquals(MathReading.SupportedLocales));
    }

    [Test]
    public void PublishedLanguageListsCannotBeMutated()
    {
        Check.Throws<NotSupportedException>(() => ((IList<string>)MathReading.Languages)[0] = "xx");
        Check.Throws<NotSupportedException>(() => ((IList<string>)MathReading.SupportedLocales)[0] = "xx");
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new Named("tlh") });
        Check.Throws<NotSupportedException>(() => ((IList<string>)catalog.Languages).Clear());
        Check.Equal("tlh", catalog.Languages[0]);
        Check.Equal("tlh", Formula("<math><mi>x</mi></math>").GetAccessibilityDescription("tlh", catalog).Language);
        Check.Equal("en", MathReading.Languages[0]);
    }

    private static MathMLNode Tree(JsonElement value)
    {
        Dictionary<string, string>? attributes = null;
        if (value.TryGetProperty("attributes", out JsonElement map))
        {
            attributes = map.EnumerateObject().ToDictionary(pair => pair.Name, pair => pair.Value.GetString()!);
        }
        List<MathMLNode>? children = null;
        if (value.TryGetProperty("children", out JsonElement list)) children = list.EnumerateArray().Select(Tree).ToList();
        string text = value.TryGetProperty("text", out JsonElement content) ? content.GetString()! : "";
        return new MathMLNode(value.GetProperty("name").GetString()!, attributes, children, text);
    }

    /// <summary>Every formula of the core's speech fixture, in every vocabulary, as the file says.</summary>
    [Test]
    public void TheFixturesFormulasReadAsTheCoreReadsThem()
    {
        int count = 0;
        foreach (string line in File.ReadLines(Fixture("tests/fixtures/golden/speech.jsonl")).Where(line => line.Trim().Length > 0))
        {
            using JsonDocument fixture = JsonDocument.Parse(line, new JsonDocumentOptions { MaxDepth = 1024 });
            MathMLNode node = Tree(fixture.RootElement.GetProperty("tree"));
            foreach (JsonProperty reading in fixture.RootElement.GetProperty("readings").EnumerateObject())
            {
                MathReading read = node.GetAccessibilityDescription(reading.Name);
                Check.Equal(reading.Value.GetString()!, read.Text, line);
                Check.Equal(reading.Name, read.Language, line);
                count++;
            }
        }
        Check.Equal(6 * 864, count);
    }

    /// <summary>A vocabulary whose words are their names, and whose phrases show what they were given.</summary>
    private class Named(string language, MathWord? missing = null, string fourth = "fourth") : IMathVocabulary
    {
        public string Language { get; } = language;

        public IReadOnlyDictionary<MathWord, string> Words { get; } =
            Enum.GetValues<MathWord>().Where(word => word != missing).ToDictionary(word => word, word => ToSnake(word.ToString()));

        public IReadOnlySet<MathWord> AccentsBefore { get; } = new HashSet<MathWord> { MathWord.AccentVector };

        public IReadOnlyDictionary<string, string> OrdinalRoots { get; } = new Dictionary<string, string> { ["4"] = fourth };

        public virtual string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag) => phrase switch
        {
            MathPhrase.Join => string.Join(" ", parts.Where(part => part.Length > 0)),
            _ => $"{ToSnake(phrase.ToString())}({string.Join(", ", parts)}; {number}; {(flag ? "true" : "false")})",
        };

        private static string ToSnake(string name) => string.Concat(name.Select((character, index) => index > 0 && (char.IsUpper(character) || (char.IsDigit(character) && !char.IsDigit(name[index - 1]))) ? "_" + char.ToLowerInvariant(character) : char.ToLowerInvariant(character).ToString()));
    }

    /// <summary>Joins its parts, after <paramref name="work"/>.</summary>
    private sealed class Composing(Action<MathPhrase> work) : Named("tlh")
    {
        public override string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag)
        {
            work(phrase);
            return string.Join(" ", parts);
        }
    }

    [Test]
    public void AHostsVocabularyReadsInItsOwnWords()
    {
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new Named("tlh"), new Named("vo", MathWord.Plus), new Named("eo", fourth: "") });
        // The one with a word missing is left out, and so is the one with an empty ordinal.
        Check.SequenceEqual(new[] { "tlh" }.Concat(MathReading.SupportedLocales), catalog.Languages);
        MathMLNode formula = Formula("<math><msup><mi>𝔸</mi><mn>2</mn></msup><mo>+</mo><mroot><mi>é</mi><mn>4</mn></mroot><mo>+</mo><mover><mi>v</mi><mo>→</mo></mover></math>");
        MathReading reading = formula.GetAccessibilityDescription("tlh", catalog);
        Check.Equal("tlh", reading.Language);
        Check.Equal("squared(𝔸; 0; false) plus ordinal_root(é, fourth; 0; false) plus accent(accent_vector, v; 0; true)", reading.Text);
        // Other locales read as they do without it.
        Check.Equal("fr", formula.GetAccessibilityDescription(new CultureInfo("fr"), catalog).Language);
        Check.Equal("en", formula.GetAccessibilityDescription("vo", catalog).Language);
    }

    /// <summary>A vocabulary with the words up to one and an accent that goes before its base.</summary>
    private sealed class UpTo(string language, MathWord last, MathWord before) : Named(language), IMathVocabulary
    {
        IReadOnlyDictionary<MathWord, string> IMathVocabulary.Words { get; } = new Named(language).Words.Where(pair => pair.Key <= last).ToDictionary(pair => pair.Key, pair => pair.Value);

        IReadOnlySet<MathWord> IMathVocabulary.AccentsBefore { get; } = new HashSet<MathWord> { before };
    }

    /// <summary>A vocabulary written before there were words past <see cref="MathWord.EndLongDivision"/> has none of them.</summary>
    [Test]
    public void AVocabularyNeedNotHaveTheFurtherWords()
    {
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new UpTo("tlh", MathWord.EndLongDivision, MathWord.AccentVector), new UpTo("vo", MathWord.AccentLeftRightArrow, MathWord.AccentAcute) });
        MathMLNode formula = Formula("<math><mi>A</mi><mo>⊕</mo><mover accent='true'><mi>x</mi><mo>´</mo></mover><mover accent='true'><mi>x</mi><mo>`</mo></mover></math>");
        Check.Equal(new MathReading("A ⊕ with_above(x, ´; 0; false) with_above(x, `; 0; false)", "tlh"), formula.GetAccessibilityDescription("tlh", catalog));
        Check.Equal(new MathReading("A circled_plus accent(accent_acute, x; 0; true) accent(accent_grave, x; 0; false)", "vo"), formula.GetAccessibilityDescription("vo", catalog));
        // The built-in ones have every word.
        foreach (string locale in MathReading.SupportedLocales)
        {
            IReadOnlyDictionary<MathWord, string> words = new MathBuiltInVocabulary(locale).Words;
            Check.Equal(Enum.GetValues<MathWord>().Length, words.Count);
            Check.True(words.Values.All(word => word.Length > 0));
        }
    }

    /// <summary>A vocabulary written before there were phrases past <see cref="MathPhrase.Result"/>, which says nothing for them.</summary>
    private sealed class WithoutLastPhrases() : Named("vo")
    {
        public override string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag) =>
            phrase > MathPhrase.Result ? "" : base.Compose(phrase, parts, number, flag);
    }

    [Test]
    public void AVocabularyNeedNotHaveTheLastPhrases()
    {
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new Named("tlh"), new WithoutLastPhrases() });
        MathMLNode formula = Formula("<math><mtable><mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mo>(</mo><mfrac linethickness='0'><mi>n</mi><mi>k</mi></mfrac><mo>)</mo></mtd></mlabeledtr><mtr><mtd><menclose notation='updiagonalstrike'><mi>x</mi></menclose></mtd><mtd><mfrac linethickness='0'><mi>n</mi><mi>k</mi></mfrac></mtd></mtr></mtable></math>");
        Check.Equal(new MathReading("equation_line(; 1; false) binomial(n, k; 0; true) , label(1; 0; false) equation_line(; 2; false) struck(x; 0; true) , above(n, k; 0; true)", "tlh"), formula.GetAccessibilityDescription("tlh", catalog));
        Check.Equal(new MathReading("row(; 1; false) open_paren fraction(n, k; 0; true) close_paren , 1 row(; 2; false) x , fraction(n, k; 0; true)", "vo"), formula.GetAccessibilityDescription("vo", catalog));
        MathMLNode cases = Formula("<math><mrow><mo>{</mo><mtable columnalign='left'><mtr><mtd><menclose notation='box'><mi>x</mi></menclose></mtd><mtd><mi>y</mi></mtd></mtr></mtable></mrow><munderover><mrow><mi>x</mi><mi>y</mi></mrow><mi>k</mi><mi>n</mi></munderover><munder><mi>max</mi><mtable><mtr><mtd><mi>x</mi></mtd></mtr><mtr><mtd><mi>y</mi></mtd></mtr></mtable></munder></math>");
        Check.Equal(new MathReading("cases(case_line(; 1; false) boxed(x; 0; true) , y; 1; false) with_above(with_below(quantity(x y; 0; false), k; 0; false), n; 0; false) under(max, conditions(x , y; 0; false); 0; false)", "tlh"), cases.GetAccessibilityDescription("tlh", catalog));
        Check.Equal(new MathReading("open_brace table(; 1; false) row(; 1; false) x , y over(under(x y, k; 0; false), n; 0; false) under(max, x , y; 0; false)", "vo"), cases.GetAccessibilityDescription("vo", catalog));
    }

    private sealed class RegionalTestVocabulary() : MathRegionalVocabulary("en-AU", new MathBuiltInVocabulary("en-GB"),
        new Dictionary<MathWord, string> { [MathWord.Plus] = "regional plus" })
    {
        public override string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag) =>
            phrase == MathPhrase.Squared ? "regional square " + parts[0] : base.Compose(phrase, parts, number, flag);
    }

    [Test]
    public void RegionalVocabularyInheritsWordsAndPhrases()
    {
        var region = new RegionalTestVocabulary();
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { region, new MathRegionalVocabulary("en-NZ", region),
            new MathRegionalVocabulary("tlh-AU", new Named("tlh")) });
        var formula = Formula("<math><mo>(</mo><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mtext>plus</mtext><mo>)</mo></math>");
        const string expected = "open round bracket regional square x regional plus plus close round bracket";
        Check.Equal(new MathReading(expected, "en-AU"), formula.GetAccessibilityDescription("en-AU", catalog));
        Check.Equal(new MathReading(expected, "en-NZ"), formula.GetAccessibilityDescription("en-NZ", catalog));
        Check.Equal("en", formula.GetAccessibilityDescription("en-CA", catalog).Language);
        var root = Formula("<math><mroot><mi>x</mi><mn>4</mn></mroot></math>");
        Check.Equal(root.GetAccessibilityDescription("en-GB").Text, root.GetAccessibilityDescription("en-AU", catalog).Text);
        Check.Equal("ordinal_root(x, fourth; 0; false)", root.GetAccessibilityDescription("tlh-AU", catalog).Text);
        var results = new System.Collections.Concurrent.ConcurrentBag<string>();
        var threads = Enumerable.Range(0, 4).Select(_ => new Thread(() =>
        {
            for (int count = 0; count < 20; count++) results.Add(formula.GetAccessibilityDescription("en-AU", catalog).Text);
        })).ToList();
        threads.ForEach(thread => thread.Start());
        threads.ForEach(thread => thread.Join());
        Check.Equal(80, results.Count);
        Check.True(results.All(text => text == expected));
    }

    /// <summary>A vocabulary that does something at each phrase.</summary>
    private sealed class Watching(Action work) : MathRegionalVocabulary("tlh", new MathBuiltInVocabulary("en"))
    {
        public override string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag)
        {
            work();
            return base.Compose(phrase, parts, number, flag);
        }
    }

    [Test]
    public void ReadingsInTurnShareAThreadAndTheirCallersContext()
    {
        MathMLNode formula = Formula("<math><msup><mi>x</mi><mn>2</mn></msup></math>");
        var threads = new HashSet<int>();
        var value = new AsyncLocal<int>();
        var seen = new HashSet<int>();
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new Watching(() =>
        {
            threads.Add(Environment.CurrentManagedThreadId);
            seen.Add(value.Value);
            value.Value = -1;
        }) });
        for (int turn = 1; turn <= 20; turn++)
        {
            value.Value = turn;
            Check.Equal(new MathReading("x squared", "tlh"), formula.GetAccessibilityDescription("tlh", catalog));
            Check.Equal(turn, value.Value);
        }
        Check.Equal(1, threads.Count);
        Check.True(!threads.Contains(Environment.CurrentManagedThreadId));
        Check.True(Enumerable.Range(1, 20).All(seen.Contains));
    }

    [Test]
    public void AVocabularyMayReadAnotherFormula()
    {
        MathMLNode formula = Formula("<math><msup><mi>x</mi><mn>2</mn></msup></math>");
        var inner = new MathVocabularyCatalog(new IMathVocabulary[] { new Watching(() => { }) });
        var readings = new List<string>();
        var outer = new MathVocabularyCatalog(new IMathVocabulary[] { new Watching(() =>
            readings.Add(formula.GetAccessibilityDescription("tlh", inner).Text)) });
        // More readers at once than threads are kept.
        var threads = Enumerable.Range(0, 2 * Environment.ProcessorCount).Select(_ => new Thread(() =>
            formula.GetAccessibilityDescription("tlh", inner))).ToList();
        threads.ForEach(thread => thread.Start());
        Check.Equal("x squared", formula.GetAccessibilityDescription("tlh", outer).Text);
        threads.ForEach(thread => thread.Join());
        Check.True(readings.Count > 0 && readings.All(reading => reading == "x squared"));
    }

    [Test]
    public void AVocabularyThatThrowsEndsTheReadingWithItsException()
    {
        MathMLNode formula = Formula("<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></math>");
        var thrown = new InvalidOperationException("no words");
        bool isFailing = true;
        int calls = 0;
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new Composing(phrase =>
        {
            if (!isFailing) return;
            calls++;
            if (phrase == MathPhrase.Squared) throw thrown;
        }) });
        var failure = Check.Throws<InvalidOperationException>(() => formula.GetAccessibilityDescription("tlh", catalog));
        Check.True(ReferenceEquals(thrown, failure));
        Check.True(failure.StackTrace!.Contains(nameof(IMathVocabulary.Compose)), failure.StackTrace);
        // The first is the one, and nothing is composed after it.
        Check.Equal(1, calls);
        // The catalog and the thread read as before.
        isFailing = false;
        Check.Equal("x plus y", formula.GetAccessibilityDescription("tlh", catalog).Text);
    }

    [Test]
    public void AVocabularyMayReadAnotherFormulaAndCatchItsException()
    {
        MathMLNode square = Formula("<math><msup><mi>x</mi><mn>2</mn></msup></math>");
        var inner = new MathVocabularyCatalog(new IMathVocabulary[] { new Composing(_ => throw new NotSupportedException("inner")) });
        int caught = 0;
        var outer = new MathVocabularyCatalog(new IMathVocabulary[] { new Composing(phrase =>
        {
            if (phrase != MathPhrase.Squared) return;
            Check.Throws<NotSupportedException>(() => square.GetAccessibilityDescription("tlh", inner));
            caught++;
        }) });
        Check.Equal("x", square.GetAccessibilityDescription("tlh", outer).Text);
        Check.Equal(1, caught);
    }

    [Test]
    public void ADeepTreeOfAHostsIsReadAsFarAsTheBounds()
    {
        var deep = new MathMLNode("mn", text: "7");
        for (int level = 0; level < 5_000; level++) deep = new MathMLNode("mrow", children: new[] { new MathMLNode("mn", text: "1"), deep });
        MathReading reading = deep.GetAccessibilityDescription("en");
        Check.True(reading.Text.StartsWith("1 1 1") && !reading.Text.Contains('7'), reading.Text);
        Check.Equal<MathLimit?>(MathLimit.Depth, reading.ExceededLimit);
        Check.Equal<MathLimit?>(null, new MathMLNode("mn", text: "7").GetAccessibilityDescription("en").ExceededLimit);
        var text = new MathMLNode("mtext", text: new string('a', 50_001));
        Check.Equal(new MathReading("", "en", MathLimit.TextLength), text.GetAccessibilityDescription("en"));
        // More than is handed over, in what is not read aloud: the tree alone knows of it.
        var hidden = new MathMLNode("mphantom", children: Enumerable.Repeat(new MathMLNode("mn", text: "7"), 100_000).ToArray());
        Check.Equal<MathLimit?>(MathLimit.Nodes, hidden.GetAccessibilityDescription("en").ExceededLimit);
    }

    [Test]
    public void AReadingOfAHostsVocabularyCanBeMadeOnManyThreads()
    {
        var catalog = new MathVocabularyCatalog(new IMathVocabulary[] { new Named("tlh") });
        MathMLNode formula = Formula("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>");
        string expected = formula.GetAccessibilityDescription("tlh", catalog).Text;
        var texts = new System.Collections.Concurrent.ConcurrentBag<string>();
        var threads = Enumerable.Range(0, 4).Select(_ => new Thread(() =>
        {
            for (int count = 0; count < 20; count++) texts.Add(formula.GetAccessibilityDescription("tlh", catalog).Text);
        })).ToList();
        threads.ForEach(thread => thread.Start());
        threads.ForEach(thread => thread.Join());
        Check.Equal(80, texts.Count);
        Check.True(texts.All(text => text == expected));
    }

    [Test]
    public void TextPastTheBasicPlaneIsReadWhole()
    {
        Check.Equal("😀 𝔸", Formula("<math><mtext>😀 𝔸</mtext></math>").AccessibilityDescription);
    }
}
