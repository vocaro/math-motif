using System.Diagnostics;
using System.Reflection;
using System.Text.RegularExpressions;
using MathMotif;

namespace MathMotif.Tests;

public class InterfaceTests
{
    private static readonly Type Native = typeof(MathMLNode).Assembly.GetType("MathMotif.Native", throwOnError: true)!;

    private static uint Expected =>
        (uint)Native.GetField("InterfaceVersion", BindingFlags.NonPublic | BindingFlags.Static)!.GetRawConstantValue()!;

    private static void CheckInterface(uint version) =>
        Native.GetMethod("CheckInterface", BindingFlags.NonPublic | BindingFlags.Static)!.Invoke(null, new object[] { version });

    [Test]
    public void TheLoadedLibraryHasTheInterfaceOfTheseDeclarations()
    {
        object version = Native.GetMethod("mml_abi_version", BindingFlags.Public | BindingFlags.Static)!.Invoke(null, null)!;
        Check.Equal(Expected, (uint)version);
        CheckInterface((uint)version);
    }

    [Test]
    public void ALibraryWithAnotherInterfaceIsRefusedByBothNumbers()
    {
        uint other = Expected + 41;
        try
        {
            CheckInterface(other);
        }
        catch (TargetInvocationException failure) when (failure.InnerException is InvalidOperationException refusal)
        {
            Check.True(refusal.Message.Contains($"has version {other} of its C interface") && refusal.Message.Contains($"needs version {Expected}."));
            return;
        }
        Check.True(false);
    }

    /// <summary>What Windows shows in the properties of the DLL, whose version is that of its crate.</summary>
    [Test(WindowsOnly = true)]
    public void TheLoadedLibraryHasAVersionResource()
    {
        // A call loads the library.
        Native.GetMethod("mml_abi_version", BindingFlags.Public | BindingFlags.Static)!.Invoke(null, null);
        using var process = Process.GetCurrentProcess();
        string file = process.Modules.Cast<ProcessModule>()
            .Single(module => string.Equals(module.ModuleName, "math_motif_windows.dll", StringComparison.OrdinalIgnoreCase)).FileName;
        var shown = FileVersionInfo.GetVersionInfo(file);
        string manifest = File.ReadAllText(Support.Fixture("src/bindings/windows/native/Cargo.toml"));
        string version = Regex.Match(manifest, "^version = \"([0-9.]+)\"", RegexOptions.Multiline).Groups[1].Value;
        Check.True(version.Length > 0, "the crate has a version");
        Check.Equal(version, shown.FileVersion, file);
        Check.Equal(version, shown.ProductVersion, file);
        Check.Equal(version + ".0", $"{shown.FileMajorPart}.{shown.FileMinorPart}.{shown.FileBuildPart}.{shown.FilePrivatePart}", file);
        Check.Equal(version + ".0", $"{shown.ProductMajorPart}.{shown.ProductMinorPart}.{shown.ProductBuildPart}.{shown.ProductPrivatePart}", file);
        Check.Equal("Math Motif", shown.ProductName, file);
        Check.Equal("math_motif_windows.dll", shown.OriginalFilename, file);
        string copyright = File.ReadLines(Support.Fixture("LICENSE")).First(line => line.StartsWith("Copyright", StringComparison.Ordinal));
        Check.Equal(copyright, shown.LegalCopyright, file);
    }

    private static nuint Count(string function) => (nuint)Native.GetMethod(function, BindingFlags.Public | BindingFlags.Static)!.Invoke(null, null)!;

    private static void CheckCounts(nuint words, nuint phrases) =>
        Native.GetMethod("CheckCounts", BindingFlags.NonPublic | BindingFlags.Static)!.Invoke(null, new object[] { words, phrases });

    [Test]
    public void TheLoadedLibraryHasTheWordsAndPhrasesOfThisAssembly()
    {
        Check.Equal((nuint)Enum.GetValues<MathWord>().Length, Count("mml_word_count"));
        Check.Equal((nuint)Enum.GetValues<MathPhrase>().Length, Count("mml_phrase_count"));
        CheckCounts(Count("mml_word_count"), Count("mml_phrase_count"));
    }

    // With one word more in the library, `mml_builtin_words` would write past what `MathBuiltInVocabulary` allocates.
    [Test]
    public void ALibraryWithAnotherNumberOfWordsOrPhrasesIsRefusedByBothNumbers()
    {
        nuint words = (nuint)Enum.GetValues<MathWord>().Length, phrases = (nuint)Enum.GetValues<MathPhrase>().Length;
        foreach ((nuint otherWords, nuint otherPhrases) in new[] { (words + 1, phrases), (words - 1, phrases), (words, phrases + 1) })
        {
            try
            {
                CheckCounts(otherWords, otherPhrases);
            }
            catch (TargetInvocationException failure) when (failure.InnerException is InvalidOperationException refusal)
            {
                Check.True(refusal.Message.Contains($"has {otherWords} words and {otherPhrases} phrases")
                    && refusal.Message.Contains($"has {words} words and {phrases} phrases."));
                continue;
            }
            Check.True(false);
        }
    }
}
