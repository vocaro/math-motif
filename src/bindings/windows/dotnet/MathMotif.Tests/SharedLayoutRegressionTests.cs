using MathMotif;
using System.Globalization;
using System.Text.Json;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

public sealed class SharedLayoutRegressionTests
{
    private static float Number(string text) => float.Parse(text, CultureInfo.InvariantCulture);

    [Test]
    public void SharedGeometry()
    {
        string[] lines = File.ReadAllLines(Fixture("tests/fixtures/ExternalFixtures/layout/shared-layout.tsv"));
        Check.Equal(25, lines.Length);
        foreach (string line in lines)
        {
            string[] fields = line.Split('\t');
            Check.Equal(7, fields.Length);
            string id = fields[0];
            var pixels = new byte[8 * 4 * 4];
            for (int alpha = 3; alpha < pixels.Length; alpha += 4) pixels[alpha] = 255;
            var icon = new MathImage(pixels, 8, 4, 32, MathImagePixelFormat.PremultipliedBgra, 1,
                MathImageStretchDirection.Horizontal, 2, 4);
            var style = Style(images: source => source == "shared-icon" ? icon : null) with
            {
                FontFile = Fixture("tests/fixtures/ExternalFixtures/fonts/" + fields[1]),
                FontVariations = fields[2] == "-" ? null : new Dictionary<uint, float> { [0x77676874] = Number(fields[2]) },
            };
            using var layout = new MathLayout(Formula(fields[5]), style,
                maximumWidth: fields[3] == "-" ? float.PositiveInfinity : Number(fields[3]),
                firstRowMaximumWidth: fields[4] == "-" ? null : Number(fields[4]));
            float[][] expected = fields[6].Split(';').Select(segment => segment.Split(',').Select(Number).ToArray()).ToArray();
            var actual = new List<float[]> { new[] { layout.Width, layout.Ascent, layout.Descent, layout.AxisHeight, layout.WidestUnbreakableWidth } };
            actual.AddRange(layout.Rows.Select(row => new[] { row.OriginX, row.OriginY, row.Width, row.Ascent, row.Descent }));
            Check.Equal(expected.Length, actual.Count, id);
            foreach (var (reference, measured) in expected.Zip(actual))
            {
                Check.Equal(reference.Length, measured.Length, id);
                foreach (var (a, b) in reference.Zip(measured)) Check.Near(a, b, 0.01, id);
            }
            if (OperatingSystem.IsWindows()) CheckRaster(layout, id);
        }
        Console.WriteLine($"Shared layout fixture: {lines.Length} geometry cases, {(OperatingSystem.IsWindows() ? lines.Length : 0)} raster cases");
    }

    private static void CheckRaster(MathLayout layout, string id)
    {
        int width = (int)Math.Ceiling(layout.Width + 32), height = (int)Math.Ceiling(layout.Ascent + layout.Descent + 32);
        var white = new MathColor(1, 1, 1, 1);
        float y = layout.Ascent + 16;
        byte[] pixels = layout.Render(width, height, 16, y, 1, white);
        Check.SequenceEqual(pixels, layout.Render(width, height, 16, y, 1, white));
        bool found = false;
        for (int row = 0; row < height; row++)
        for (int column = 0; column < width; column++)
        {
            int index = 4 * (row * width + column);
            if (pixels[index] == 255 && pixels[index + 1] == 255 && pixels[index + 2] == 255) continue;
            found = true;
            Check.True(column >= 14 && column + 1 <= 18 + layout.Width && row >= 14 && row + 1 <= 18 + layout.Ascent + layout.Descent, id);
        }
        Check.True(found, id);
    }

    [Test]
    public void SharedExternalCorpusIsBoundedAndRepeatable()
    {
        int accepted = 0, rejected = 0;
        foreach (string dataset in new[] { "openstax-precalculus", "sre-mathspeak" })
        {
            using var manifest = JsonDocument.Parse(File.ReadAllText(Fixture($"tests/fixtures/ExternalFixtures/Corpus/{dataset}/manifest.json")));
            foreach (JsonElement sample in manifest.RootElement.GetProperty("cases").EnumerateArray())
            {
                string id = sample.GetProperty("id").GetString()!;
                string? expected = sample.TryGetProperty("expectedInvalidMarkup", out var invalid) ? invalid.GetString() : null;
                try
                {
                    MathMLNode formula = Formula(sample.GetProperty("markup").GetString()!);
                    var style = Style() with { FontSize = sample.GetProperty("fontSize").GetSingle() };
                    using var a = new MathLayout(formula, style);
                    using var b = new MathLayout(formula, style);
                    float[] bounds = { a.Width, a.Ascent, a.Descent };
                    Check.True(bounds.All(value => float.IsFinite(value) && value >= 0 && value <= 50000), id);
                    Check.SequenceEqual(bounds, new[] { b.Width, b.Ascent, b.Descent });
                    Check.Equal<string?>(null, expected, id);
                    accepted++;
                }
                catch (MathLayoutException.InvalidMarkup failure)
                {
                    Check.Equal(expected, failure.Reason, id);
                    rejected++;
                }
            }
        }
        Check.Equal(393, accepted);
        Check.Equal(3, rejected);
        Console.WriteLine($"Shared external corpus: {accepted} layouts, {rejected} expected rejections");
    }

}
