using System.Runtime.InteropServices;
using MathMLMotif;

namespace MathMLMotif.Tests;

[AttributeUsage(AttributeTargets.Method)]
public sealed class TestAttribute : Attribute
{
    /// <summary>Whether the test needs the Windows build of the library.</summary>
    public bool WindowsOnly { get; init; }
}

public sealed class AssertionException(string message) : Exception(message);

public static class Check
{
    public static void Equal<T>(T expected, T actual, string? message = null)
    {
        if (!EqualityComparer<T>.Default.Equals(expected, actual)) throw new AssertionException($"{message}\nexpected: {expected}\n  actual: {actual}");
    }

    public static void Near(double expected, double actual, double tolerance, string? message = null)
    {
        if (!(Math.Abs(expected - actual) <= tolerance)) throw new AssertionException($"{message}\nexpected: {expected} (within {tolerance})\n  actual: {actual}");
    }

    public static void True(bool condition, string? message = null)
    {
        if (!condition) throw new AssertionException(message ?? "expected true");
    }

    public static void NotEqual<T>(T unexpected, T actual)
    {
        if (EqualityComparer<T>.Default.Equals(unexpected, actual)) throw new AssertionException($"did not expect: {actual}");
    }

    public static void SequenceEqual<T>(IEnumerable<T> expected, IEnumerable<T> actual)
    {
        if (!expected.SequenceEqual(actual)) throw new AssertionException($"expected: [{string.Join(", ", expected)}]\n  actual: [{string.Join(", ", actual)}]");
    }

    /// <summary>The exception that <paramref name="work"/> throws, which must be a <typeparamref name="T"/>.</summary>
    public static T Throws<T>(Action work) where T : Exception
    {
        try
        {
            work();
        }
        catch (Exception failure)
        {
            if (failure is T expected) return expected;
            throw new AssertionException($"expected {typeof(T).Name}, got {failure}");
        }
        throw new AssertionException($"expected {typeof(T).Name}");
    }
}

/// <summary>What the tests share.</summary>
public static class Support
{
    /// <summary>The directory with rust/Cargo.toml in it, above the test program.</summary>
    public static string RepositoryRoot { get; } = FindRoot();

    private static string FindRoot()
    {
        for (var directory = new DirectoryInfo(AppContext.BaseDirectory); directory != null; directory = directory.Parent)
        {
            if (File.Exists(Path.Combine(directory.FullName, "rust", "Cargo.toml"))) return directory.FullName;
        }
        throw new InvalidOperationException("The repository's root is not above " + AppContext.BaseDirectory);
    }

    /// <summary>The library of the core: the path in MATHML_NATIVE_LIBRARY, else the one that cargo built.</summary>
    public static IntPtr ResolveNativeLibrary(string name, System.Reflection.Assembly assembly, DllImportSearchPath? path)
    {
        if (name != "mathml_motif_windows") return IntPtr.Zero;
        string? given = Environment.GetEnvironmentVariable("MATHML_NATIVE_LIBRARY");
        if (!string.IsNullOrEmpty(given)) return NativeLibrary.Load(given);
        string file = OperatingSystem.IsWindows() ? "mathml_motif_windows.dll" : OperatingSystem.IsMacOS() ? "libmathml_motif_windows.dylib" : "libmathml_motif_windows.so";
        foreach (string profile in new[] { "debug", "release" })
        {
            string candidate = Path.Combine(RepositoryRoot, "rust", "target", profile, file);
            if (File.Exists(candidate)) return NativeLibrary.Load(candidate);
        }
        return IntPtr.Zero;
    }

    public static string Fixture(string relative) => Path.Combine(RepositoryRoot, relative);

    /// <summary>
    /// Ahem: every glyph is a square an em wide, from 0.2 em below the baseline to 0.8 em above. It has
    /// ASCII and no MATH table, so a formula of ASCII in it is laid out the same on every system.
    /// </summary>
    public static string Ahem { get; } = Fixture("Tests/MathMLMotifTests/ExternalFixtures/fonts/Ahem.ttf");

    public static MathMLNode Formula(string markup) => MathMLNode.Parse(System.Text.Encoding.UTF8.GetBytes(markup));

    /// <summary>A style at 20 units in Ahem, as the reference values of these tests were measured: rust/capi/examples/describe.c prints them.</summary>
    public static MathStyle Style(MathColor? color = null, bool isDisplay = false, MathImageProvider? images = null) =>
        new(20f) { Color = color ?? MathColor.Black, IsDisplay = isDisplay, FontFile = Ahem, ImageProvider = images };
}
