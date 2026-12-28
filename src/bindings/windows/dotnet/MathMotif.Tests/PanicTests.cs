using System.Runtime.InteropServices;
using MathMotif;
using static MathMotif.Tests.Support;

namespace MathMotif.Tests;

/// <summary>
/// A panic in the core is a <see cref="MathLayoutException.Internal"/>, and the library works afterwards. The
/// program runs these alone, with <c>--panics</c>, on a library that <c>scripts/build-panic-tests.sh windows</c>
/// builds: the one that is shipped, which the other tests run on, cannot be made to panic.
/// </summary>
public sealed unsafe class PanicTests
{
    private const string Xml = "<math><mfrac><mi>a</mi><msqrt><mn>2</mn></msqrt></mfrac></math>";
    private const string Latex = @"\frac{a}{\sqrt{2}}";

    /// <summary>
    /// Makes one call of this thread into the core panic: the next, before it does anything, or the next that
    /// parses or lays out, once it has its result (<c>src/capi/src/hooks.rs</c>).
    /// </summary>
    private static void PanicNext(bool isAfterWork) => Hook(isAfterWork ? (byte)1 : (byte)0);

    private static readonly delegate* unmanaged<byte, void> Hook = (delegate* unmanaged<byte, void>)NativeLibrary.GetExport(
        ResolveNativeLibrary("math_motif_windows", typeof(MathMLNode).Assembly, null), "math_motif_test_panic");

    /// <summary>What the library makes of the formula: its tree from both parsers, its size and its reading.</summary>
    private static (MathMLNode Node, MathMLNode Latex, float Width, float Ascent, float Descent, string Reading) Results()
    {
        MathMLNode node = Formula(Xml);
        using var layout = new MathLayout(node, Style());
        return (node, MathMLNode.ParseLatex(Latex), layout.Width, layout.Ascent, layout.Descent, node.AccessibilityDescription);
    }

    // Before any panic. It also has the library checked, which the first call does.
    private static readonly (MathMLNode Node, MathMLNode Latex, float Width, float Ascent, float Descent, string Reading) Before = Results();

    private static void LayOut()
    {
        using var layout = new MathLayout(Before.Node, Style());
    }

    private static void OnAnotherThread(Action work)
    {
        Exception? failure = null;
        var thread = new Thread(() =>
        {
            try { work(); }
            catch (Exception caught) { failure = caught; }
        });
        thread.Start();
        thread.Join();
        if (failure != null) throw new AssertionException($"on another thread: {failure}");
    }

    /// <summary>
    /// The library gives what it gave before any panic, on this thread and on another, and an error of the
    /// markup is still that error, with its own detail.
    /// </summary>
    private static void CheckWorks()
    {
        void Work()
        {
            Check.True(Before.Width > 0 && Before.Reading.Length > 0);
            Check.Equal(Before, Results());
            Check.Equal("video", Check.Throws<MathLayoutException.Unsupported>(() => { using var layout = new MathLayout(new MathMLNode("video"), Style()); }).Element);
        }
        Work();
        OnAnotherThread(Work);
    }

    private static void CheckInternal(bool isAfterWork, Action work)
    {
        PanicNext(isAfterWork);
        Check.Throws<MathLayoutException.Internal>(work);
    }

    [Test]
    public void APanicBeforeAParseIsAnInternalError()
    {
        CheckWorks();
        CheckInternal(false, () => Formula(Xml));
        CheckInternal(false, () => MathMLNode.ParseLatex(Latex));
        CheckWorks();
    }

    [Test]
    public void APanicAfterAParseIsAnInternalError()
    {
        CheckInternal(true, () => Formula(Xml));
        CheckInternal(true, () => MathMLNode.ParseLatex(Latex));
        CheckWorks();
    }

    [Test]
    public void APanicInALayoutIsAnInternalError()
    {
        CheckInternal(true, LayOut);
        CheckWorks();
    }

    [Test]
    public void APanicOnAnotherThreadIsAnInternalErrorThere()
    {
        OnAnotherThread(() => CheckInternal(true, LayOut));
        CheckWorks();
    }

    [Test]
    public void TheLibraryWorksAfterManyPanics()
    {
        for (int count = 0; count < 100; count++) CheckInternal(true, LayOut);
        CheckWorks();
    }
}
